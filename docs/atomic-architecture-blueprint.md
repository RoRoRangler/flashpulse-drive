# Atomic Architecture Blueprint: Pure Core / Imperative Shell & Guardrails

How to structure a security-critical desktop or systems application so **100% of safety-critical decisions** are atomized, testable without hardware, and mathematically provable—while keeping UI and OS side effects cleanly isolated.

---

## 1. The Core Structural Rule: Three Strict Tiers

Most bugs happen when business invariants (`"never format the boot disk"`), OS execution (`Command::new("diskutil")`), and UI state live inside the same 1,500-line handler. FlashPulse Drive separates the system into three one-way layers:

```mermaid
flowchart LR
    UI["src/ (Reactive UI)<br/>Presentation & explicit confirmation"] -->|"Typed IPC payloads"| Shell["src-tauri/ (Imperative Shell)<br/>OS commands, FS/TOCTOU syscalls, Keychain, SQLite"]
    Shell -->|"Pure values & slices"| Core["crates/flashpulse-core/ (Pure Core)<br/>Validators, FSMs, alloc invariants, pure math"]
```

| Layer | Allowed Dependencies | Forbidden Dependencies | Verification Tools |
| :--- | :--- | :--- | :--- |
| **`flashpulse-core` (Pure Core)** | Pure Rust (`std::alloc`, `plist` bytes, `serde` data) | **Zero** Tauri, AppKit, UI, SQLite, `tokio`, network I/O, or direct `Command::new` outside explicit traits | `cargo test`, `proptest`, `Miri`, `Kani`, `clippy` |
| **`src-tauri/` (Imperative Shell)** | Core crate, OS syscalls, IOKit, SQLite, Keychain, Tauri | Inline duplicate validation policy (must call Core) | Workspace tests, `clippy -D warnings`, static security gates |
| **`src/` (Reactive UI)** | Svelte 5, typed IPC wrappers | `{@html` sinks, direct shell access, trusting UI-only guards | `svelte-check`, `vitest`, Vite build, CSP |

---

## 2. The Atomization Rubric: When to Split vs. When to Stop (Anti-Ravioli Rules)

Code atomization is **never** about hitting an arbitrary line count or slicing files for visual symmetry. Splitting 10-line helpers into separate single-caller files produces *ravioli code*—more indirection, harder security audits, and zero extra safety.

We split code **only** when a boundary enforces one of four objective engineering properties:

| Decision Boundary | Question to Ask | Why Split Here? | When to **STOP** Splitting |
| :--- | :--- | :--- | :--- |
| **1. Blast Radius (Irreversibility)** | *"Could a bug here wipe a disk, delete user files, corrupt raw pointers, or leak a secret?"* | Isolates high-stakes invariants so reviewers audit one cohesive choke point. | Stop once all callers share the single choke point (e.g., `validate_bsd_partition`, `path_guard`). |
| **2. Purity / Side-Effect Seam** | *"Where do messy OS syscalls, clocks, and UI frameworks end and pure decisions begin?"* | Lets pure logic run deterministically in milliseconds under `Kani`, `Miri`, and `proptest` on Linux or macOS. | Don't split thin Tauri IPC shims (`25–90` LOC) or cohesive helpers into extra crates. |
| **3. Solver Tractability** | *"Can a SAT/SMT solver (`Kani`) or UB VM (`Miri`) prove this without `format!`/`Regex`/`.exp()` blowup?"* | Separates zero-alloc kernels (`check_bsd_partition_bytes`) from rich `String` wrappers or regexes. | Stop at ONE generic implementation (Pattern B below) rather than duplicating a separate "model copy." |
| **4. Fault & Change Isolation** | *"Does UI layout churn risk breaking safety logic or crashing other tabs?"* | Isolates Svelte error boundaries (`TabBoundary`) and confirmation modals (`FormatSafetyModal`). | Never create 5–20 line single-caller `.ts` helper files—inline tiny display helpers in their component. |

---

## 3. Five Design Patterns Used Across `flashpulse-core`

### Pattern A: Zero-Alloc Verdict Core + Rich-Error Wrapper
Symbolic model checkers (`Kani`) blow up when tracing `format!` allocations, while human users need descriptive error messages. Split every validator into two layers in the same file:

1. **Verdict core (`&[u8]` / `&str` -> `Result<(), GuardError>`):** Stack-only, zero-alloc, `Copy` enums or byte scanners (`check_bsd_partition_bytes`, `check_raw_deletion_bytes`). Verified exhaustively by `#[kani::proof]`.
2. **Public wrapper (`&str` -> `Result<(), String>`):** Calls the verdict core and formats user-friendly `"Security Shield Blocked: ..."` errors. Invoked by `src-tauri/`.

### Pattern B: Eliminating Model-vs.-Production Drift (Generic Monomorphization)
A classic formal-methods mistake is proving a simplified integer "model" while production runs a separate `String`/`serde_json::Value` function—letting bugs slip into production unnoticed.

Instead, [`approval_fsm.rs`](../crates/flashpulse-core/src/approval_fsm.rs) uses **one generic core** (`consume_approval_generic<T, O, S, M, E>`):
- **In `Kani` proofs:** Monomorphized with zero-alloc `Copy` types (`u128`, `u8`, `u64`, `CopyMediaIdentity`).
- **In production (`src-tauri/`):** Monomorphized via `consume_approval_ticket` (`String`, `serde_json::Value`, `MediaIdentity`).

Because both instantiate the exact same Rust function, `Kani` proves the real ordering, single-use `slot.take()`, TTL expiration, and equality semantics shipped to users.

### Pattern C: Imperative Shell Resolves, Pure Core Decides (Pre & Post Syscall)
Never evaluate security policy only on uncanonicalized strings, and never skip lexical checks before touching the filesystem:
1. Run pure lexical pre-checks (`validate_raw_deletion_path`) **before** any syscall (`symlink_metadata`, `canonicalize`).
2. Perform minimal, symlink-safe resolution in the Imperative Shell (`deletion_entry` using parent `canonicalize()` + verbatim leaf bytes).
3. Pass canonical strings back into pure policy (`validate_deletion_path_policy`) **before** performing any mutation (`Trash`, `unlink`, `newfs_exfat`).

### Pattern D: OS Trait Seams for Deterministic Fault Injection & Proofs
Wrap side-effectful OS interactions behind minimal traits with **zero** implementation leakage:
- [`DiskCommandRunner`](../crates/flashpulse-core/src/os_traits.rs): Production `SystemDiskCommandRunner` shells out to `/usr/sbin/diskutil info -plist`; test `MockDiskRunner` injects missing APFS physical stores, non-zero exit codes, and forged external boot disks deterministically in <1ms.
- [`FormatRunner`](../crates/flashpulse-core/src/approval_fsm.rs): Production runner invokes macOS `diskutil`/`osascript`/`newfs_exfat`; symbolic `SymbolicRunner` in Kani proves `write()` is **mathematically unreachable** unless `revalidate -> authorize -> revalidate -> unmount -> revalidate` all succeed.

### Pattern E: Finite State Machines & Byte Scanners Instead of Booleans/Regexes
- `WorkerCoordinator` ([`worker_fsm.rs`](../crates/flashpulse-core/src/worker_fsm.rs)) binds each stress-test run to a monotonic `u64` `run_id`, ensuring stale background threads cannot clear or overwrite a newly started run.
- `check_bsd_device_bytes` / `check_bsd_partition_bytes` ([`validation.rs`](../crates/flashpulse-core/src/validation.rs)) replace `regex::Regex` with exact 25-line byte scanners so both runtime callers and `#[kani::proof]` share identical zero-alloc code.

---

## 4. Fail-Closed Security Guardrails Catalog

Every guardrail built into FlashPulse Drive follows **fail-closed defaults**: if metadata is missing, unreadable, malformed, or ambiguous, the operation aborts rather than guessing "safe."

| Domain | Guardrail | Concrete Mechanism in This Codebase |
| :--- | :--- | :--- |
| **Boot Container Firewall** | Reject primary boot disk and APFS physical backing stores even behind external buses. | [`os_traits.rs`](../crates/flashpulse-core/src/os_traits.rs) resolves `ParentWholeDisk` and `APFSPhysicalStores` for `/` and `/System/Volumes/Data`; `validation::validate_bsd_partition` rejects `disk0*` (including `disk00s*`). |
| **Destructive Authorization** | Single-use, 60s TTL, scope- & media-bound token + 3× revalidation. | [`approval_fsm.rs`](../crates/flashpulse-core/src/approval_fsm.rs) + [`format_lab.rs`](../src-tauri/src/commands/format_lab.rs) bind `(token, operation, scope, device, TotalSize, DiskUUID)` and revalidate before auth, unmount, and write. |
| **Deletion & Symlink Hygiene** | Block system roots, traverse attempts, top-level `$HOME`, and `Keychains`; preserve leaf verbatim. | [`path_guard.rs`](../crates/flashpulse-core/src/path_guard.rs) + [`security.rs`](../src-tauri/src/security.rs) check `symlink_metadata` without following leaf symlinks and pass the path via `osascript` `on run argv` (zero string interpolation). |
| **Privilege Containment** | Never weaken raw block nodes (`chmod 666`) or shell-interpolate arguments. | Zero `chmod 666` anywhere (enforced by [`verify-all.sh`](../scripts/verify-all.sh)); parameterized `argv` arrays only. |
| **Temp Files & Cross-Volume Safety** | Prevent symlink races and overwriting source recovery clusters. | [`recovery.rs`](../src-tauri/src/commands/recovery.rs) enforces `dest.dev() != src.dev()`, `O_NOFOLLOW`, `create_new(true)`, and [`path_guard::sanitize_recovery_filename`](../crates/flashpulse-core/src/path_guard.rs). |
| **Secrets & Network Isolation** | Offline by default; zero secret leakage via CLI args, SQLite, or SSRF. | [`validation.rs`](../crates/flashpulse-core/src/validation.rs) (`validate_https_endpoint`, `validate_api_key`) + [`privacy.rs`](../crates/flashpulse-core/src/privacy.rs) (`redact_volume_label`, `sanitize_json_secrets`, `format_key_preview`) + macOS Keychain via `security -i` stdin + `0600` temp `curl -K` config. |
| **Frontend XSS & Boundary Isolation** | Strict CSP, zero raw HTML injection, isolated component boundaries. | Zero `{@html` anywhere in `src/` (enforced by CI & [`verify-all.sh`](../scripts/verify-all.sh)), wrapped in [`TabBoundary.svelte`](../src/lib/TabBoundary.svelte). |

---

## 5. Adopt This Blueprint in Your Own Project

See **[`docs/templates/README.md`](templates/README.md)** for ready-to-copy templates covering:
1. A pure-core Rust module with zero-alloc verdict checks, `Kani` proofs, `proptest`, and `Miri` tests (`starter-core-lib.rs`).
2. Path-gated GitHub Actions formal CI (`starter-ci-formal.yml`).
3. A one-command local verification & static security gate (`starter-verify-all.sh`).
4. A pre-release security & formal-methods review checklist (`security-guardrails-checklist.md`).
