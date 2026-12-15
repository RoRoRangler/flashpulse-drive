# Atomic Architecture Blueprint & Future-App Security Playbook

How to design, simplify, and verify a high-risk desktop or systems app—covering **both** isolated safety primitives **and** the messy seams where UI, backend state, OS tools, and external hardware interact.

---

## 1. The Core Structural Rule: Three One-Way Layers

Most catastrophic bugs happen when business rules (*"never format the boot disk"*), OS syscalls (`diskutil`, `lsblk`, `open`), and UI buttons live inside one 1,500-line handler. FlashPulse Drive forces dependencies to point **strictly inward**:

```mermaid
flowchart LR
    UI["src/ (Reactive UI)<br/>Presentation & explicit confirmation"] -->|"Typed IPC payloads"| Shell["src-tauri/ (Imperative Shell)<br/>OS commands, FS/TOCTOU syscalls, Keychain, SQLite"]
    Shell -->|"Pure values & slices"| Core["crates/flashpulse-core/ (Pure Core)<br/>Validators, FSMs, alloc invariants, pure math"]
```

| Layer | Allowed Dependencies | Forbidden Dependencies | Verification Tools |
| :--- | :--- | :--- | :--- |
| **`flashpulse-core` (Pure Core)** | Only **3 runtime deps** (`plist`, `serde`, `serde_json`) | **Zero** Tauri, UI, `regex`, `once_cell`, SQLite, `tokio`, network I/O, or unmocked `Command::new` | `cargo test`, `proptest`, `Loom`, `Miri`, `Kani`, `cargo-mutants`, `cargo-fuzz` |
| **`src-tauri/` (Imperative Shell)** | Core crate, OS syscalls (`rustix::fs::statvfs`), Keychain/`libsecret`, SQLite (`rusqlite 0.44`) | Inline duplicate safety policy (must call Core), `unsafe { libc::statvfs }`, `once_cell`/`regex` | Workspace tests (`macOS` + `Linux`), `clippy -D warnings`, `cargo-deny`, static gates |
| **`src/` (Reactive UI)** | Svelte 5, typed IPC wrappers | `{@html` sinks, direct shell access, trusting UI-only guards | `svelte-check`, `vitest`, Vite build, `npm audit`, CSP |

---

## 2. The Atomization Rubric: When to Split vs. When to Stop (Anti-Ravioli Rules)

Splitting code purely for short line counts creates **ravioli code**—dozens of tiny files that make security audits *harder* without eliminating bugs. Split code **only** when a boundary buys one of four concrete properties:

| Decision Boundary | Question to Ask | Why Split Here? | When to **STOP** Splitting |
| :--- | :--- | :--- | :--- |
| **1. Blast Radius (Irreversibility)** | *"Could a bug here wipe a disk, delete files, corrupt pointers, or leak a key?"* | Forces every dangerous action through one auditable choke point. | Stop once all callers share that choke point (`validate_bsd_partition`, `path_guard`). |
| **2. Side-Effect Seam** | *"Where do OS tools, clocks, and UI end and pure decisions begin?"* | Lets core logic run under `Kani`, `Loom`, and `Miri` in milliseconds on macOS or Linux. | Do not split thin 30-line IPC shims into extra crates. |
| **3. Solver Tractability** | *"Can `Kani` or `Miri` prove this without `format!`/heap blowup?"* | Separates zero-alloc kernels (`check_*_bytes`) from rich `String` wrappers. | Keep ONE generic FSM (`consume_approval_generic`) rather than a simplified separate model copy. |
| **4. Fault & Change Isolation** | *"Could UI layout churn crash another tab or bypass a confirm modal?"* | Isolates Svelte `TabBoundary` error fences and `FormatSafetyModal`. | Never create single-caller 10-line `.ts` files—inline display helpers where used. |

---

## 3. Five Reusable Primitives Used Across `flashpulse-core`

### Primitive A: Zero-Alloc Verdict Core + Rich-Error Wrapper
Symbolic provers blow up on `format!`, while humans need clear error messages. Keep both in the same module:
1. **Verdict core (`&[u8]` -> `bool` / `Copy` `GuardError`):** Zero-alloc byte scanners (`check_bsd_partition_bytes`, `check_linux_partition_bytes`, `check_tm_snapshot_bytes`, `check_raw_deletion_bytes`, `preview_secret_bytes`). Proven by `#[kani::proof]` & fuzzed in `fuzz/`.
2. **Rich wrapper (`&str` -> `Result<_, String>`):** Formats user-facing errors cleanly (`validate_bsd_partition`, `validate_tm_snapshot_name`).

### Primitive B: Generic Single-Source State Machine (Zero Model Drift)
Never maintain a simplified integer "model" for Kani and a second copy for production. [`approval_fsm.rs`](../crates/flashpulse-core/src/approval_fsm.rs) shares **one generic function** `consume_approval_generic<T, O, S, M, E>`:
- **`Kani`** checks it with fixed `Copy` types (`u128`, `u8`, `u64`, `CopyMediaIdentity`).
- **`Loom`** checks two concurrent threads racing on `Mutex<Option<ApprovalRecord>>`.
- **Production (`src-tauri/`)** runs it via `consume_approval_ticket` (`String`, `MediaIdentity`).
- In all modes, `slot.take()` destroys the ticket **before** validating fields so failed attempts can never be replayed.

### Primitive C: Resolve in the Shell, Decide in the Core (Pre & Post Syscall)
Symlinks turn naive path checks into TOCTOU holes:
1. Check raw user path lexically (`validate_raw_deletion_path`) **before** touching disk.
2. Resolve the parent safely without following a leaf symlink (`deletion_entry` using `parent.canonicalize()` + verbatim leaf bytes).
3. Re-check canonicalized path + `$HOME` (`validate_deletion_path_policy`) **before** trashing or deleting.

### Primitive D: OS Trait Seams (Securing Interactions, Not Just Functions)
Primitives are useless if callers lie or OS tools return weird output. Wrap OS queries and multi-step side effects behind small traits:
- [`DiskCommandRunner`](../crates/flashpulse-core/src/os_traits.rs) (`macOS diskutil info -plist`) & [`LinuxDiskCommandRunner`](../crates/flashpulse-core/src/os_traits.rs) (`lsblk -J` + `findmnt`): fault-injected with `MockDiskRunner` / `MockLinuxDiskRunner` (14 adversarial topology tests covering APFS physical stores, LUKS, LVM, MD RAID, Btrfs subvolumes, and malformed JSON).
- [`FormatRunner`](../crates/flashpulse-core/src/approval_fsm.rs): enforces strict ordering **`revalidate -> authorize -> revalidate -> unmount -> revalidate -> write`**, proven both symbolically in `Kani` and asynchronously against OS hot-plug events in [`docs/formal/FormatProtocol.tla`](formal/FormatProtocol.tla).

### Primitive E: Monotonic Coordinator + 2-Safety Privacy Boundary
- `WorkerCoordinator` ([`worker_fsm.rs`](../crates/flashpulse-core/src/worker_fsm.rs)) pairs a mutex-protected `active_run_id` with per-run `Arc<AtomicBool>` cancel tokens—exhaustively verified across every thread interleaving by **Loom**.
- `privacy.rs` enforces **2-safety non-interference** in `Kani`: distinct secrets or volume names produce bitwise-identical masked exports (`redact_volume_label_for_export`, `preview_secret_bytes`).

---

## 4. How the Pieces Interact Safely Across Seams

Real failures usually cross boundaries: UI timeout drift, background cancellation racing `finish_run()`, or a user pulling an SD card after clicking Confirm:

1. **Confirmation ↔ Backend Lock (`approval_fsm` + `Loom` + `FormatProtocol.tla`)**: Two simultaneous confirmation requests cannot redeem the same token (`loom_single_use_approval_slot_concurrent_race`); expired tokens (`>= 60s`) or swapped hardware UUIDs burn the ticket and abort.
2. **Backend Worker ↔ Background Threads (`worker_fsm` + `Loom`)**: Starting run `N+1` atomically cancels token `N`; stale thread `N` always sees `finish_run(N) == false` and cannot wipe run `N+1`.
3. **App ↔ OS Hot-Plug Hardware (`os_traits` + `FormatProtocol.tla` + 3× Revalidation)**: Before `authorize`, before `unmount`, and immediately before `mkfs`/`newfs_exfat`, live OS topology is re-queried and checked against the approved boot-disk firewall. *(And as [`docs/formal/README.md`](formal/README.md) documents honestly, the physical instant between `StepReval3` and child-process `open(2)` remains an OS-kernel hardware boundary mitigated by exclusive unmount locking.)*

---

## 5. End-to-End Playbook for Future Apps ("Be Quieter, Then Verify")

Use this repeatable 7-step workflow when starting any new security-sensitive app:

1. **Step 0 — Simplify First (*"The Quieter You Are, the More You Hear"*):**
   Before adding heavy proofs, delete code and crates you don't truly need. Every removed parser or `unsafe` block is an entire bug class you no longer have to defend or test.
   - Replace small fixed-grammar `regex` checks with flat byte scanners (drops `regex` from the TCB and makes Kani fast).
   - Replace `once_cell` with standard Rust `LazyLock` / `OnceLock`.
   - Replace raw `unsafe { libc::* }` wrappers (`statvfs`, etc.) with audited safe bindings (`rustix::fs::statvfs`).
2. **Step 1 — Carve Out `crates/<app>-core` (`no GUI, no network, no IO`):**
   Put every high-blast-radius rule in a pure library crate compiling cleanly on both macOS and Linux. Start from [`docs/templates/starter-core-lib.rs`](templates/starter-core-lib.rs).
3. **Step 2 — Define Trait Seams at Every OS/Network Boundary:**
   Never shell out or query clocks/UUIDs inside policy code. Put external queries behind tiny traits so deterministic fault-injection mocks run in milliseconds without real hardware.
4. **Step 3 — Stack Proofs Where Each Tool Shines:**
   - **Data/bounds/2-safety privacy** → `#[kani::proof]` with tight `unwind(N)` bounds.
   - **Locks/atomics/stale workers** → `#[cfg(all(test, loom))]` with 2-thread exhaustive models.
   - **Raw pointers / `unsafe`** → `cargo +nightly miri test`.
   - **Floats & arbitrary UTF-8** → `proptest`.
   - **Async multi-actor protocols** → short TLA+ spec in `docs/formal/`.
5. **Step 4 — Attack Your Own Tests Locally (`cargo-mutants` & `cargo-fuzz`):**
   Never assume high coverage means strong tests. Run `cargo mutants` locally on your security modules (caught 65 blind spots on FlashPulse Core's first pass!) and wire `fuzz/` harnesses on untrusted binary/JSON/XML inputs.
6. **Step 5 — Lock Down Supply Chain (`deny.toml` + `npm audit`):**
   Check advisories, licenses, yanked crates, and sources locally before tagging (`cargo deny check` caught a real bundled SQLite CVE that upgrading `rusqlite` fixed).
7. **Step 6 — Automate Locally First, Keep CI Path-Gated & Lean:**
   Put formatting, Clippy `-D warnings`, unit/property tests, Loom concurrency, `cargo-deny`, frontend checks, and static pattern bans (`chmod 666`, `{@html`, `Command::new("git")`, real user paths) inside one local script (`./scripts/verify-all.sh`) and copy [`docs/templates/starter-ci-formal.yml`](templates/starter-ci-formal.yml) so heavy cloud runners only trigger when core code changes.

---

## 6. Fail-Closed Security Guardrails Catalog

| Domain | Guardrail | Concrete Mechanism in This Codebase |
| :--- | :--- | :--- |
| **Boot Container Firewall** | Reject primary boot disk and APFS / LUKS / LVM / MD / Btrfs backing stores even behind external buses. | [`os_traits.rs`](../crates/flashpulse-core/src/os_traits.rs) + [`validation.rs`](../crates/flashpulse-core/src/validation.rs) (`disk0*` & `loop`/`dm-*`/`md*` blocked) |
| **Destructive Authorization** | Single-use, 60s TTL, scope- & media-bound token + 3× revalidation + race-safe lock. | [`approval_fsm.rs`](../crates/flashpulse-core/src/approval_fsm.rs) + [`FormatProtocol.tla`](formal/FormatProtocol.tla) + `Loom` |
| **Deletion & Symlink Hygiene** | Block system roots, `..`, `$HOME` subdirs, macOS `Keychains`, Linux `.ssh`/`.gnupg`/`.local/share/keyrings`. | [`path_guard.rs`](../crates/flashpulse-core/src/path_guard.rs) + [`security.rs`](../src-tauri/src/security.rs) (`symlink_metadata`, `argv` only) |
| **Privilege Containment & FFI** | Zero `chmod 666`; zero shell string interpolation; safe `rustix::fs::statvfs`. | Enforced by [`scripts/verify-all.sh`](../scripts/verify-all.sh) & `clippy -D warnings` |
| **Temp Files & Cross-Volume Safety** | Prevent symlink races and overwriting source recovery media. | [`recovery.rs`](../src-tauri/src/commands/recovery.rs) (`dest.dev() != src.dev()`, `O_NOFOLLOW`, `create_new(true)`, flat filenames) |
| **Secrets & Privacy Non-Interference** | Offline by default; zero CLI/SQLite secrets; 2-safety masked keys & labels. | [`privacy.rs`](../crates/flashpulse-core/src/privacy.rs) + `validate_https_endpoint` + Keychain/`libsecret` stdin + `0600` config |
| **Frontend & Supply Chain** | Strict CSP, zero `{@html`, zero unpatched dependency CVEs. | [`deny.toml`](../deny.toml) + [`TabBoundary.svelte`](../src/lib/TabBoundary.svelte) + [`verify-all.sh`](../scripts/verify-all.sh) |

Ready-to-copy templates live in **[`docs/templates/`](templates/README.md)**.
