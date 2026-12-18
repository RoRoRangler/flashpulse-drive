# First-Principles Guide to Formal Methods & High-Assurance Verification

> **Meta-Purpose of This Repository:** FlashPulse Drive is both a hardware-native storage diagnostics app (macOS & Linux) and a **living textbook** for building high-risk desktop software you can actually prove safe. Every invariant in [`crates/flashpulse-core`](../crates/flashpulse-core/Cargo.toml) was isolated so readers can study real-world unit tests, property-based tests, `Loom` concurrency model checks, `Miri` memory safety checks, `Kani` bounded proofs, `TLA+` async protocol specs, `cargo-mutants` bug-injection checks, and `cargo-fuzz` harnesses working together in one codebase.

---

## In Plain English: Why Bother With Formal Methods?

Normal tests spot-check **specific examples you happened to think of**:

> *"When I tested `/dev/disk0s1`, the app blocked it."*

That proves one case. It does **not** prove whether some strange combination of slashes, upper/lowercase letters, a sudden USB drive swap between step 2 and step 3, or two threads racing at the exact same microsecond can slip past your safety checks.

**Formal methods invert that.** Instead of guessing 20 bad examples, you state a clear rule (*"never expose middle bytes of a key"*, *"never redeem a one-time approval twice"*, *"never format the boot disk"*), and automated math and simulation tools test **entire families of inputs and timing orders at once**—including the **seams** where the UI, backend locks, and operating system hand work back and forth.

### Four Rules of Thumb
Reach for formal checks whenever a mistake is:
- **Irreversible:** Wiping a partition, unmounting a volume, trashing user files.
- **Timing-sensitive (at the seams):** Two background jobs racing, an approval expiring mid-action, or hardware disappearing mid-format (`Loom`, `TLA+`).
- **Low-level memory work:** Custom aligned DMA buffers, raw pointers, binary byte carving (`Miri`, `Kani`, `cargo-fuzz`).
- **Security/privacy critical:** Path traversal, secret redaction, SSRF URL filters, supply-chain packages (`Kani` 2-safety proofs, `cargo-deny`, static gates).

---

## 1. What Are Formal Methods (From First Principles)?

Instead of spot-checking examples, formal verification encodes a **universal property (invariant)** over all possible states within a bounded model and asks an automated checker (`Kani`/CBMC, `Loom`, `Miri`, or `TLC`) to either **prove no counterexample exists** or hand you the exact trace that breaks your assumption.

Crucially, checking isolated helper functions isn't enough—bugs love the **boundaries and seams** between components:
- **`Kani`** checks data invariants inside pure functions and generic FSMs (**26 proofs**).
- **`Loom`** checks every possible thread interleaving across `Mutex` + `AtomicBool` locks (**3 concurrency models**).
- **`TLA+`** checks the asynchronous protocol across **UI → Backend Approval Lock → Worker Pipeline → OS Hot-Plug Adversary** ([`docs/formal/FormatProtocol.tla`](formal/FormatProtocol.tla)).
- **`cargo-mutants` & `cargo-fuzz`** check whether your *tests and parsers* actually catch injected bugs and malformed binary blobs.

---

## 2. The Multi-Rung Verification Stack

No single tool catches every class of bug. FlashPulse Drive stacks complementary verification layers so fast checks run in seconds on every edit and deep mathematical proofs seal critical invariants:

```mermaid
flowchart TB
    R1["Rung 1: Compiler Types, Ownership & Strict Clippy (-D warnings)"]
    R2["Rung 2: Unit & Fault-Injection Tests (MockDiskRunner, MockLinuxDiskRunner, FormatRunner)"]
    R3["Rung 3: Property & Fuzz Testing (proptest + 4 cargo-fuzz targets)"]
    R4["Rung 4: Exhaustive Thread-Race Checking (Loom — 3 concurrent FSM models)"]
    R5["Rung 5: Undefined Behavior VM (Miri — Stacked/Tree Borrows & cross-thread Drop)"]
    R6["Rung 6: Bounded Model Checking (Kani / CBMC — 26 exhaustive symbolic proofs)"]
    R7["Rung 7: Async Cross-Layer Choreography (TLA+ FormatProtocol.tla)"]
    R8["Rung 8: Test-Strength, Supply-Chain & Repo Gates (cargo-mutants, cargo-deny, npm audit, verify-all.sh)"]

    R1 --> R2 --> R3 --> R4 --> R5 --> R6 --> R7 --> R8
```

| Rung | Tool | Plain-Language Role | Catches What Earlier Rungs Miss |
| :--- | :--- | :--- | :--- |
| **1. Types & Lints** | `rustc`, `clippy -D warnings` | Enforces lifetimes, `Send`/`Sync`, exhaustive `match`, zero warnings. | Use-after-free, unsafe cross-thread sharing, forgotten enum cases. |
| **2. Unit & Fault Tests** | `cargo test`, `MockDiskRunner`, `MockLinuxDiskRunner` | Tests known bad paths and simulates broken/lying OS commands (`diskutil`, `lsblk`, `findmnt`). | Broken OS JSON/plist payloads, mismatched mount points, LUKS/Btrfs boot links. |
| **3. Property & LibFuzzer Tests** | `proptest`, `fuzz/` (`cargo-fuzz`) | Bombards validators & EXIF/plist/lsblk parsers with random bytes, `NaN`/`±Inf`, and traversal strings. | Edge crashes on weird Unicode/binary blobs (`sanitize_volume_label`, `parse_jpeg_exif_bytes`). |
| **4. Thread-Race Exhaustion** | `loom` (`RUSTFLAGS="--cfg loom"`) | Explores **every valid thread schedule** across locks and atomics in [`worker_fsm.rs`](../crates/flashpulse-core/src/worker_fsm.rs) & [`approval_fsm.rs`](../crates/flashpulse-core/src/approval_fsm.rs). | Subtle race windows where an old cancelled task clears a new task or two requests spend one token. |
| **5. Undefined Behavior VM** | `cargo +nightly miri test` | Executes compiled MIR under strict pointer provenance, alignment, and initialization rules. | Mismatched `alloc`/`dealloc` `Layout`, uninitialized reads, dangling pointers, leaks on `Drop`. |
| **6. Bounded Model Checking** | `cargo kani` (`CBMC 0.68.0`) | Turns Rust functions into SAT/SMT logic formulas where `kani::any()` stands for **every possible input at once**. | Exhaustive integer/bit/byte-scanner edge cases AND **2-safety privacy proofs** (`privacy.rs`). |
| **7. Async System Spec** | `TLA+` ([`FormatProtocol.tla`](formal/FormatProtocol.tla)) | Models concurrent UI, backend single-use mutex, TTL clock, and OS hot-plug card swaps. | Protocol deadlocks, stale run interleavings, and replay attacks across async boundaries. |
| **8. Test, Supply-Chain & Repo Gates** | `cargo-mutants`, `cargo-deny`, `npm audit`, `scripts/verify-all.sh` | Deliberately injects bugs to test our tests; audits `Cargo.lock` & `npm` CVEs; scans code/docs for `chmod 666`, `{@html`, `Command::new("git")`, and home paths. | Weak unit tests that miss flipped `!=`/`==`, vulnerable transitive C libs (`RUSTSEC-2026-0459`), and repo hygiene leaks. |

---

## 3. How `Kani` (Including 2-Safety), `Loom`, and `Miri` Work

### Standard Safety vs. 2-Safety Non-Interference (`Kani`)
- **Single-execution safety:** Runs `f(x)` with symbolic `x = kani::any()` and proves no panic, overflow, or invalid return occurs (**21 proofs**).
- **2-safety privacy proof (non-interference):** Runs `f` **twice side-by-side** on two different symbolic secrets `(s1, s2)` that differ arbitrarily in hidden fields:
  - In [`privacy.rs`](../crates/flashpulse-core/src/privacy.rs), `proof_2safety_volume_redaction_non_interference` proves two completely different volume names `(l1, l2)` produce the exact same exported string given the same removability bit.
  - `proof_2safety_short_secret_non_interference` and `proof_2safety_long_secret_interior_non_interference` prove keys of differing lengths (`len1 != len2`) and differing interior bytes produce the **exact same masked preview** (`FullyMasked` or `p0 p1 p2 ... s0 s1 s2 s3`).

### Exhaustive Concurrency Schedules (`Loom`)
Unit stress tests with `std::thread::spawn` only observe the few thread schedules your CPU happened to pick that second. `Loom` swaps out `std::sync::{Arc, Mutex, AtomicBool}` for instrumented equivalents under `#[cfg(loom)]` and deterministically replays **every valid interleaving**:
1. `loom_concurrent_start_and_stale_finish` — proves two simultaneous `start_run()` calls always cancel the older token and never allow the stale ID to clear the newer run.
2. `loom_concurrent_finish_and_request_stop` — proves concurrent `request_stop()` and `finish_run()` leaves coordinator state consistent.
3. `loom_single_use_approval_slot_concurrent_race` — proves two concurrent consumers racing on `Option<ApprovalRecord>` let **at most and exactly one** succeed while the loser gets `MissingApproval`.

---

## 4. Real Bugs & Verification Lessons Caught in Practice

### Five Real Code Bugs Caught by Tests, Fuzzing & Proofs
1. **Silent `i64 -> i32` Wrap in Health Scoring (`telemetry_math.rs`):** `relo as i32 * 5` could overflow negative when SMART attributes spiked, *adding* points to a failing drive. Fixed cleanly: `relo.saturating_mul(5).min(40) as i32`.
2. **Divide-by-Zero in Block Sampling (`approval_fsm.rs`):** `sample % blocks` panicked if a tiny benchmark file had `blocks == 0`. Fixed totally: `sample_block_index` returns `Option<u64>`.
3. **`NaN` / `±Inf` Propagation in Arrhenius Retention (`telemetry_math.rs`):** Raw `f64` values from IPC could poison `.exp()` / `.powf()`. Sanitized via `.is_finite()` fallbacks and `.clamp(-40.0, 150.0)`.
4. **Mismatched Raw Root Bypass in Deletion Policy (`path_guard.rs`, caught by `cargo-fuzz`):** `fuzz_path_guard` synthesized `raw = "/"` paired with `canonical = "/mnt/..."`, bypassing the canonical-only `PROTECTED_SYSTEM_ROOTS` check inside `validate_deletion_path_policy`. Fixed with defense-in-depth root rejection inside `validate_raw_deletion_path`.
5. **1-Byte Boundary Overwrite in `AlignedBuffer` Proptest (`aligned_buffer.rs`, caught by macOS CI):** `prop_aligned_buffer_invariants` hit `size = 1, fill = 0`, overwriting byte `0` with `fill ^ 0x55` before asserting byte `0 == fill ^ 0xFF`. Fixed by guarding the tail-byte write with `if size > 1`.

### Blind Spots Caught by `cargo-mutants` (Deliberate Bug Injection)
Running `cargo-mutants` (`270` mutants across the 5 security/FSM/memory core modules: `approval_fsm.rs`, `worker_fsm.rs`, `privacy.rs`, `aligned_buffer.rs`, `path_guard.rs`) immediately caught **65 surviving mutants** even though our suite already had Kani + proptest! Why?
- `approval_fsm.rs` had **5 surviving mutants** (`TokenMismatch`, `OperationMismatch`, `ScopeMismatch`, `MediaIdentityMismatch`, and `guarded_format` ordering) because `#[cfg(kani)]` proved them while normal `#[cfg(test)]` hadn't explicitly tested rejected branches!
- `path_guard.rs` (`validate_raw_deletion_path`, `validate_deletion_path_policy`, `validate_recovery_dest_policy`, and `/home/<other_user>/.config`) had wrapper paths and `..` segment math where `proptest` `"*"` rarely generated valid-looking `"/Users/demo/../etc/passwd"` strings!
- `privacy.rs` lacked an asymmetric multi-byte UTF-8 boundary test and a mixed `&["", "secret"]` empty-entry check (leading us to harden `format_key_preview` with `prefix.is_empty() || suffix.is_empty()` so half-split UTF-8 secrets fail closed to `"••••••••"`!).
- **Final `cargo-mutants` result after adding targeted tests:** Across the same **270 mutants** (6 unviable), survivors dropped from **65 → 11** (`236` caught + `17` timeouts = **95.8% viable kill rate**), with **0 missed** in `approval_fsm.rs`, **0 missed** in `worker_fsm.rs`, **0 missed** in `privacy.rs`, only `Drop::drop` leak lines in `aligned_buffer.rs` (checked by Miri), and 9 equivalent/redundant loop/slash index mutations in `path_guard.rs`.

### TCB Reduction & Supply-Chain Hardening Lessons
1. **Cut the TCB Before You Verify More:** Removing `regex` and `once_cell` completely from **both** `crates/flashpulse-core` and `src-tauri` (replacing `TM_SNAPSHOT_RE` with zero-alloc `check_tm_snapshot_bytes` and `once_cell` with standard Rust `LazyLock`/`OnceLock`) shrank `flashpulse-core` to **3 runtime crates** (`plist`, `serde`, `serde_json`) and brought Time Machine snapshot validation under `Kani`.
2. **Eliminate Raw `unsafe` FFI Duplicates:** Replacing all 4 `unsafe { libc::statvfs(...) }` blocks in `src-tauri/` with safe `rustix::fs::statvfs` removed every unnecessary `unsafe` filesystem call from the app backend.
3. **`cargo-deny` Catches Real Transitive Risk:** Running `cargo deny check` surfaced `RUSTSEC-2026-0459` (CVE-2026-119375 in older bundled SQLite inside `rusqlite 0.31`) plus patchable `rustix`, `serde_json`, `tokio`, and `url` advisories—resolved cleanly by upgrading to `rusqlite 0.44`, migrating timestamps off unmaintained `chrono` to `time`, and updating locked crates with zero direct dependency exceptions in [`deny.toml`](../deny.toml).

### Six Kani CBMC Rules Learned the Hard Way
1. **Keep Proof Cores Zero-Allocation (`no Vec`, `no String`, `no format!`):** Separate zero-alloc verdict functions (`check_raw_deletion_bytes`, `check_tm_snapshot_bytes`, `preview_secret_bytes`) from `String` callers.
2. **Always Set Tight `#[kani::unwind(N)]` Bounds:** Set one past max array/loop iteration.
3. **Avoid `Regex` & Unbounded Heap Buffers Inside Kani:** Replace fixed-grammar regexes (`check_bsd_partition_bytes`, `check_linux_partition_bytes`, `check_tm_snapshot_bytes`) with flat byte scanners; reserve `cargo-fuzz` + `proptest` for arbitrary-length strings.
4. **Prevent Model-vs.-Production Drift via Generics:** Share `consume_approval_generic<T, O, S, M, E>` directly between `Kani`, `Loom`, `proptest`, and production `consume_approval_ticket`.
5. **Flatten Loops & Avoid Symbolic Fat-Pointer Merging:** Replacing nested `slice::split()` iterators with flat $O(N)$ `while` loops turned 15-minute CI timeouts into sub-second proofs over all $65{,}536$ case combinations of `Library/Keychains`.
6. **Keep Transcendental Floats (`.exp()`, `.powf()`) on `proptest`:** Save SAT solver cycles for discrete security, pointer, FSM, and information-flow proofs.

---

## 5. Complete Verification Inventory (`26` Kani Proofs + `Loom` + `Miri` + `TLA+` + `proptest` + `fuzz/`)

| Core Module | Tier | Kani (`26`) | Loom (`3`) | Exact Invariants Proved & Runtime Checks |
| :--- | :--- | :---: | :---: | :--- |
| [`aligned_buffer.rs`](../crates/flashpulse-core/src/aligned_buffer.rs) | **Security / Memory** | **2** | — | Exact-layout 4096-byte aligned alloc/drop; zero-size `PageAlignedMarker` non-null/aligned sentinel; overflow rejection. + `proptest` & cross-thread `Send`/`Drop` under **Miri**. |
| [`approval_fsm.rs`](../crates/flashpulse-core/src/approval_fsm.rs) | **Security-Critical** | **3** | **1** | Single-use `slot.take()` non-replay, 60s TTL, scope/UUID binding (`consume_approval_generic`); `guarded_format` 3× revalidation; total `sample_block_index`. + **Loom** concurrent race proof & **0/14** `cargo-mutants` misses. |
| [`path_guard.rs`](../crates/flashpulse-core/src/path_guard.rs) | **Security-Critical** | **4** | — | Blocks `\0`, relative paths, `..` traversal, `/System/<any_2_ascii>`, all $65{,}536$ ASCII case variants of `Library/Keychains`, Linux `.ssh`/`.gnupg`/`.local/share/keyrings`; flat safe recovery filenames. + `proptest` & `fuzz_path_guard`. |
| [`validation.rs`](../crates/flashpulse-core/src/validation.rs) | **Security-Critical** | **6** | — | Byte scanners `check_bsd_partition_bytes`, `check_linux_partition_bytes` (`/dev/sd*N`, `mmcblk*pN`, `nvme*n*pN`), & `check_tm_snapshot_bytes` (`proof_validate_tm_snapshot_byte_scanner`); cluster power-of-two bounds; `1..=11` ASCII volume labels. + 7 `proptest` suites & `fuzz_validators`. |
| [`privacy.rs`](../crates/flashpulse-core/src/privacy.rs) | **Security / Privacy** | **4** | — | `key_preview_plan` exposure bounds **plus 3 2-safety non-interference proofs** (`proof_2safety_volume_redaction_non_interference`, `proof_2safety_short_secret_non_interference`, `proof_2safety_long_secret_interior_non_interference`). + 3 `proptest` suites & **0/27** `cargo-mutants` misses. |
| [`worker_fsm.rs`](../crates/flashpulse-core/src/worker_fsm.rs) | **Concurrency / Integrity** | **1** | **2** | Monotonic run IDs; stale worker ID `< active` cannot finish/clobber newer run; `u64::MAX` preserves active state. + **2 Loom** interleaving proofs, 25× barrier tests, `proptest` thermal monotonicity, & **0/26** `cargo-mutants` misses. |
| [`carving.rs`](../crates/flashpulse-core/src/carving.rs) | **Integrity / Parsing** | **3** | — | `compute_crc7 <= 0x7F`; deterministic block pattern round-trip & mismatch counter. + `proptest`, 25+ binary signatures under **Miri**, & `fuzz_carving_jpeg_exif`. |
| [`telemetry_math.rs`](../crates/flashpulse-core/src/telemetry_math.rs) | **Defensive Resilience** | **1** | — | Total `0..=100` SMART score without `i64 -> i32` truncation. + 4 `proptest` suites (`NaN`/`±Inf` Arrhenius monotonicity, dielectric bounds, thermal saturation). |
| [`sd_intel.rs`](../crates/flashpulse-core/src/sd_intel.rs) | **Parsing / Deduplication** | **2** | — | Zero-alloc MID lookup (`decode_manufacturer_id`, `decode_sd_manufacturer_name`, `decode_controller_intel`) never panics & returns non-empty labels; `proof_parse_hex_pair_total_and_exact` verifies all 65,536 `(u8, u8)` byte pairs. Re-exports `compute_crc7`. |
| [`os_traits.rs`](../crates/flashpulse-core/src/os_traits.rs) | **Cross-Layer Seam** | — | — | Trait seams isolating macOS `diskutil` XML & Linux `lsblk -J` / `findmnt` LUKS/LVM/MD/Btrfs boot topology. + 14 fault-injection mock tests, `proptest`, & `fuzz_os_topology_parsers`. |
| [`docs/formal/FormatProtocol.tla`](formal/FormatProtocol.tla) | **System Protocol** | — | — | TLA+ spec checked automatically in CI via `TLC` (`tla2tools.jar v1.8.0`) verifying `NoWrongMediaFormatted`, `NoTokenReplay`, `SingleActiveWriter` across UI, Mutex, TTL clock & OS hot-plug events. |

---

## 6. Run Everything Locally

```bash
# Always-on fast local suite (includes Loom & cargo-deny when installed):
./scripts/verify-all.sh

# Exhaustive Loom concurrency model checking directly (~1s on stable Rust):
RUSTFLAGS="--cfg loom" cargo test -p flashpulse-core --lib loom_tests

# Supply-chain & license check:
cargo deny check

# Optional Mutation Testing on security core (cargo install cargo-mutants):
cargo mutants -p flashpulse-core --jobs 4 --timeout 15 \
  --exclude-re "(kani_proofs|worker_lifecycle_transitions)" \
  -f crates/flashpulse-core/src/approval_fsm.rs \
  -f crates/flashpulse-core/src/worker_fsm.rs \
  -f crates/flashpulse-core/src/privacy.rs \
  -f crates/flashpulse-core/src/aligned_buffer.rs \
  -f crates/flashpulse-core/src/path_guard.rs

# Optional Nightly Miri (strict provenance & UB):
rustup toolchain install nightly --component miri
MIRIFLAGS="-Zmiri-disable-isolation" PROPTEST_CASES=16 cargo +nightly miri test -p flashpulse-core

# Optional Kani Bounded Model Checking (exact mathematical proofs):
cargo install --locked kani-verifier && cargo kani setup
cargo kani -p flashpulse-core --output-format=terse

# Optional Continuous Fuzzing (see fuzz/README.md):
cargo +nightly fuzz run fuzz_validators -- -max_total_time=30

# Optional TLA+ Model Checker (requires Java + tla2tools.jar):
java -XX:+UseParallelGC -cp tla2tools.jar tlc2.TLC -config docs/formal/FormatProtocol.cfg docs/formal/FormatProtocol.tla
```

Next: read the **[Secure App Playbook](secure-app-playbook.md)** (plain-language cross-app guide covering desktop and web/WASM seams), the **[Atomic Architecture Blueprint](atomic-architecture-blueprint.md)**, and browse [`docs/templates/`](templates/README.md). Automated weekly/dispatch `cargo-fuzz` (4 targets) and `cargo-mutants` (3 zero-miss core modules: `approval_fsm`, `worker_fsm`, `privacy`) live in [`.github/workflows/formal-deep.yml`](../.github/workflows/formal-deep.yml).
