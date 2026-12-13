# First-Principles Guide to Formal Methods & High-Assurance Verification

> **Meta-Purpose of This Repository:** FlashPulse Drive is both a hardware-native macOS storage diagnostics app and a **living textbook** for building high-risk desktop software you can actually prove safe. Every invariant in `crates/flashpulse-core` was extracted and hardened so readers can study real-world unit tests, property-based tests, `Miri` undefined-behavior checks, `Kani` bounded model checking proofs, and static security gates working together in one codebase.

---

## 1. What Are Formal Methods (From First Principles)?

When a normal unit test passes, it proves **one fact about one concrete input**:

> *"When I called `validate_bsd_partition("/dev/disk0s1")`, it returned an error."*

It says nothing mathematically about the remaining $2^{8 \times 20}$ possible strings, an `i64::MAX` vendor SMART counter, an unaligned zero-byte DMA buffer dropped on another thread, or a race where two threads invoke a single-use approval token simultaneously.

**Formal methods** invert that burden. Instead of spot-checking examples, you state a **universal property (invariant)** over *all possible inputs* within a model—and let a mathematical engine (`Kani`/CBMC, `Miri`, or an SMT/type solver) either **prove that no counterexample exists** or hand you the exact counterexample that breaks your assumption.

### When Do You Need Formal Verification?
Reach for formal verification whenever a bug is **irreversible**, **invisible to casual testing**, or **security-critical**:
- **Destructive I/O:** Formatting partitions, unmounting drives, deleting or trashing files.
- **Unsafe memory / FFI / alignment:** Custom DMA allocators (`AlignedBuffer`), `unsafe` raw pointers, zero-copy slice parsing (`carving.rs`).
- **Concurrency & state machines:** Single-writer locks, single-use authorization tokens, cancellation epochs (`WorkerCoordinator`, `ApprovalCore`).
- **Untrusted binary/network parsing:** EXIF/plist/header parsers, SSRF URL filters, header-injection guards.

---

## 2. The 6-Rung Verification Ladder

No single tool catches every class of bug. FlashPulse Drive stacks six complementary verification layers so cheap checks catch mistakes in milliseconds and deep mathematical checks seal the hardest invariants:

```mermaid
flowchart TB
    R1["Rung 1: Static Types & Ownership<br/>(Rust compiler, strict Clippy -D warnings)"]
    R2["Rung 2: Deterministic Unit & Fault-Injection Tests<br/>(cargo test, MockDiskRunner, FormatRunner)"]
    R3["Rung 3: Property-Based Fuzzing (proptest)<br/>(Hundreds of random/Edge-case inputs + monotonic laws)"]
    R4["Rung 4: Dynamic Memory & UB Checking (Miri)<br/>(Tree/Stacked Borrows, alignment, strict provenance, cross-thread Drop)"]
    R5["Rung 5: Bounded Model Checking (Kani / CBMC)<br/>(Symbolic kani::any() exhaustive SAT/SMT proof of all paths)"]
    R6["Rung 6: Static Security & PII Hygiene Gate<br/>(verify-all.sh: 0 chmod 666, 0 HTML sinks, 0 secret/home leaks)"]

    R1 --> R2 --> R3 --> R4 --> R5 --> R6
```

| Rung | Tool | What It Actually Does | Catches What Earlier Rungs Miss |
| :--- | :--- | :--- | :--- |
| **1. Types & Lints** | `rustc`, `clippy -D warnings` | Enforces lifetimes, `Send`/`Sync`, exhaustiveness, zero unused/suspicious constructs. | Prevents use-after-free, data races on safe types, missing `enum` arms. |
| **2. Unit & Fault Injection** | `cargo test`, `MockDiskRunner`, `SymbolicRunner` | Tests known bad inputs and simulates broken OS tools (`diskutil` failure, conflicting APFS XML, unmount failure). | Verifies real OS command parsing errors and recovery paths cleanly. |
| **3. Property-Based Testing** | `proptest` | Generates hundreds of adversarial strings, `NaN`/`±Inf` floats, integer extremes, then *shrinks* any failure to the minimal case. | Finds weird boundary crashes (`NaN`, integer edge cases, multi-byte UTF-8 slicing) and checks **transcendental float laws** (`.exp()`, `.powf()`). |
| **4. Undefined Behavior VM** | `cargo +nightly miri test` | Executes compiled MIR in an abstract interpreter tracking every byte's provenance, initialization, alignment, and aliasing borrow stack. | Catches allocator `Layout` mismatches, out-of-bounds pointer math, uninitialized reads, and `Send`/`Drop` UB inside `unsafe`. |
| **5. Bounded Model Checking** | `cargo kani` (`CBMC`) | Translates MIR into a bit-accurate SAT/SMT formula where `kani::any()` represents **every possible value simultaneously** up to `#[kani::unwind(N)]`. | **Exhaustively** proves every integer/bit/enum/state-machine path—never relies on lucky random seeds. |
| **6. Repo Security & PII Gate** | `scripts/verify-all.sh` (Python) | Scans source, frontend, build `dist/`, and docs for banned patterns (`chmod 666`, `{@html`, `Command::new("git")`, real home paths). | Prevents regressions at the repo & UI integration boundary that unit tests never see. |

---

## 3. How `Kani` and `Miri` Work Under the Hood

### How `Kani` Works (Symbolic Bit-Vector SAT/SMT)
When you write:
```rust
let sample: u64 = kani::any();
let blocks: u64 = kani::any();
match sample_block_index(sample, blocks) {
    None => assert_eq!(blocks, 0),
    Some(idx) => {
        assert!(blocks > 0);
        assert!(idx < blocks);
    }
}
```
Kani does **not** pick 10 random `(sample, blocks)` pairs. It lowers the function to CBMC intermediate form with two symbolic 64-bit bit-vectors ($2^{128}$ combinations!), encodes `assert!` and `panic!` conditions as Boolean clauses, and asks a SAT/SMT solver: **"Does any bit assignment satisfy `!invariant` or trigger a panic/overflow?"** If the solver returns `UNSAT`, the invariant holds for **every possible `(u64, u64)` pair in mathematics**.

### How `Miri` Works (Operational Memory Semantics)
Formal SAT solvers excel at pure values and fixed-size arrays, while `Miri` excels at **real heap pointers, thread spawns, and `unsafe` lifetimes**. In `crates/flashpulse-core/src/aligned_buffer.rs`, our buffer allocates 4096-byte aligned memory using `std::alloc::{alloc_zeroed, dealloc}`. Miri runs the allocation, zero-size `NonNull::dangling()` sentinel path, and cross-thread `thread::spawn(move || drop(buf))`, proving under Stacked/Tree Borrows that:
1. Allocation and deallocation `Layout` are bit-identical.
2. Zero-sized allocations (`size == 0`) never ask the global allocator for a zero-byte block yet still return a 4096-byte aligned non-null pointer (`PageAlignedMarker`).
3. No uninitialized bytes are ever read through slices.

---

## 4. Real Bugs & Formalization Pitfalls We Caught in Practice

Building this codebase taught us concrete lessons that textbooks rarely mention:

### Three Real Bugs Caught During Atomization
1. **Silent `i64 -> i32` Truncation/Overflow in Health Scoring (`telemetry_math.rs`):**
   - Original code: `score -= (relo as i32 * 5).min(40);`
   - Why it failed under formal reasoning: If a malfunctioning SMART controller reports `reallocated_sectors > i32::MAX / 5` (or wraps into negative values when cast `as i32`), `.min(40)` keeps the negative number and *subtracts a negative penalty*—artificially inflating a failing drive's score!
   - Fix proved by Kani (`proof_health_score_total_and_bounded`): `relo.saturating_mul(5).min(40) as i32`.
2. **Divide/Remainder-by-Zero in Random Cluster Offset (`approval_fsm.rs`):**
   - Original code: `fn block_index(sample: u64, blocks: u64) -> u64 { sample % blocks }`
   - Why it failed under symbolic analysis: If a tiny benchmark file had `target_bytes < block_size`, `block_count` equaled `0`, panicking the sweep worker mid-run.
   - Fix proved total by Kani (`proof_sample_block_index_never_panics_and_in_bounds`): `sample_block_index` returns `Option<u64>` (`None` on `0`, `Some(sample % blocks)` otherwise).
3. **`NaN` / `±Inf` Poisoning in Arrhenius Retention Physics (`telemetry_math.rs`):**
   - Original code plugged raw `f64` from IPC straight into `exp()` and `.powf()`. Non-finite floats serialized to broken JSON/UI states or masked real division-by-zero (`rated_pe == 0`).
   - Fix verified by `proptest`: `compute_arrhenius_metrics` explicitly sanitizes non-finite temperatures to `25.0` °C, clamps `-40.0..=150.0` °C, and guards `rated_pe.max(1)`.

### Five Kani CBMC Rules Learned the Hard Way
1. **Keep Proof Cores Zero-Allocation (`no Vec`, `no String`, `no format!`):** Rust's `core::fmt` machinery pulls deep recursive formatting loops into CBMC that blow up SAT memory or hit unbounded unwind limits. Separate a zero-alloc verdict core (`sanitize_volume_label_buf`, `check_raw_deletion_bytes`, `consume_approval_core`) from its `String`/`format!` caller!
2. **Always Set Explicit `#[kani::unwind(N)]`:** Loops over slices or finite arrays need a tight upper bound one past the loop length (e.g., `#[kani::unwind(10)]` for `[u8; 8]`).
3. **Avoid Symbolic `Vec<u8>` Sizes and `regex::Regex` in Kani:** `Regex` NFA/DFA engines and arbitrary-length heap buffers explode solver clauses. Test fixed `[u8; N]` byte arrays (`[u8; 8]` for strings/paths, `[u8; 16]`/`[u8; 32]` for binary headers) in Kani, and pair with `proptest` for arbitrary-length strings and compiled regexes.
4. **Prevent Model-vs.-Production Drift via Generics:** Never maintain one simplified FSM for `Kani` and a second copy for production. Parameterize `consume_approval_generic<T, O, S, M, E>` over Copy types in `Kani` and `String`/`MediaIdentity` in production so the proof targets the exact monomorphized logic shipped in binaries.
5. **Eliminate Symbolic Fat-Pointer Merging, Nested `split()` Iterators & `Regex` in Kani Harnesses (Real CI Postmortem):** On CI runs `48485312960`–`48491523778`, indexing `&[&str]` slices, branching across `&'static str` literals, or calling `slice::split().filter()` over 29 symbolic bytes caused $O(N^3)$ CBMC loop unrolling and hit the 15-minute job cap. Replacing nested `slice::split()` iterators with flat $O(N)$ `while` loops, fixed short stack buffers (`*b"/System/xx"`), and symbolic ASCII case-bit flips across `check_user_hierarchy_segments` proves all $2^7 \times 2^9 = 65{,}536$ case combinations of `Library/Keychains` in sub-second time—and replacing `regex::Regex` in `validate_bsd_partition` with a zero-alloc byte scanner (`check_bsd_partition_bytes`) brought our primary boot-disk guard directly under `Kani`.
6. **Keep Transcendental Float Math & Cosmetic Heuristics on Rungs 2–3 (`proptest` + Unit Tests):** Symbolic `f64` `.exp()`/`.powf()` division and pure display deltas don't need SAT solvers; save `Kani` (`unwind`) budget for **security-critical** invariants (`i64::saturating_mul` scoring, pointers, FSMs, paths, secrets).

---

## 5. Complete Verification Inventory (`20` Kani Proofs Across `8` Modules + `proptest` + `Miri`)

Every `#[kani::proof]` in [`crates/flashpulse-core`](../crates/flashpulse-core/src/lib.rs) runs in `.github/workflows/ci.yml` (`Kani 0.68.0` on `ubuntu-latest`):

| Core Module | Tier | Kani Proofs (`20` Total) | Exact Invariant Proved | Paired `proptest` / `Miri` Coverage |
| :--- | :--- | :---: | :--- | :--- |
| [`aligned_buffer.rs`](../crates/flashpulse-core/src/aligned_buffer.rs) | **Security / Memory** | **2** | Exact-layout 4096-byte aligned alloc/drop; zero-size `PageAlignedMarker` non-null/aligned safety; overflow rejection. | `proptest` sizes/fills + cross-thread `Send`/`Drop` under **Miri**. |
| [`approval_fsm.rs`](../crates/flashpulse-core/src/approval_fsm.rs) | **Security-Critical** | **3** | Generic single-use `slot.take()` non-replay, 60s TTL, and scope/UUID binding (`consume_approval_generic`); `guarded_format` 3× revalidation ordering; total `sample_block_index`. | `proptest` over arbitrary `(u64, u64)` + single-use property fuzzing. |
| [`path_guard.rs`](../crates/flashpulse-core/src/path_guard.rs) | **Security-Critical** | **4** | Blocks `\0`, relative paths, and `..` traversal; blocks `/System/<any_2_ascii>`, all $65{,}536$ ASCII case combinations of `Library/Keychains`, and Linux `.ssh`/`.gnupg`/`.local/share/keyrings`; recovery filenames strictly flat & safe. | 2 `proptest` suites + macOS & Linux root/prefix determinism tests. |
| [`validation.rs`](../crates/flashpulse-core/src/validation.rs) | **Security-Critical** | **5** | Zero-alloc byte scanners `check_bsd_partition_bytes` & `check_linux_partition_bytes` (`/dev/sd*N`, `/dev/mmcblk*pN`, `/dev/nvme*n*pN`) block `disk0*`, whole disks, `loop`/`dm-*`, and metacharacters; `validate_cluster_size_kb_value` returns `16..=4096` power-of-two; `sanitize_volume_label_buf` outputs `1..=11` ASCII `[A-Z0-9_-]`. | 6 `proptest` suites (SSRF IPs, header-injection keys, BSD & Linux partitions, labels). |
| [`privacy.rs`](../crates/flashpulse-core/src/privacy.rs) | **Security / Privacy** | **1** | `key_preview_plan` never exposes full keys or short secrets (`len <= 8 => FullyMasked`, `len >= 9 => exposed < len`). | 2 `proptest` suites (`sanitize_json_secrets` + masked preview safety). |
| [`worker_fsm.rs`](../crates/flashpulse-core/src/worker_fsm.rs) | **Concurrency / Integrity** | **1** | Monotonic run IDs; stale worker ID `< active` cannot finish/clobber newer run; `u64::MAX` exhaustion preserves active state. | 25x multithreaded barrier tests + `proptest` thermal monotonicity. |
| [`carving.rs`](../crates/flashpulse-core/src/carving.rs) | **Integrity / Parsing** | **3** | `compute_crc7` always `<= 0x7F`; pattern round-trip & corruption count. | `proptest` arbitrary bytes, 25+ container signatures (`detect_signature_from_bytes`), & injected JPEGs under **Miri**. |
| [`telemetry_math.rs`](../crates/flashpulse-core/src/telemetry_math.rs) | **Defensive Resilience** | **1** | Composite health score total (`0..=100`, `Failed => 0`, critical warning `=> 5`) without `i64 -> i32` overflow. | 4 `proptest` suites (health score, Arrhenius monotonicity & `NaN`/`±Inf`, factory bounds, thermal saturation). |
| [`os_traits.rs`](../crates/flashpulse-core/src/os_traits.rs) | **Security-Critical** | — | Trait seams decoupling `diskutil info -plist` (`macOS`) and `lsblk -J`/`findmnt` (`Linux`) from removable-drive firewall policy. | `MockDiskRunner` (7 macOS) & `MockLinuxDiskRunner` (7 Linux LUKS/LVM/Btrfs/MMC) fault-injection tests + 3 `proptest` suites. |

---

## 6. Try It Yourself Locally

```bash
# Always-on fast local suite (~15–25s):
./scripts/verify-all.sh

# Optional Nightly Miri (Strict provenance & UB detection):
rustup toolchain install nightly --component miri
MIRIFLAGS="-Zmiri-disable-isolation" PROPTEST_CASES=16 cargo +nightly miri test -p flashpulse-core

# Optional Kani Bounded Model Checking (exact mathematical proofs):
cargo install --locked kani-verifier && cargo kani setup
cargo kani -p flashpulse-core --output-format=terse
```

Next: read the **[Atomic Architecture Blueprint](atomic-architecture-blueprint.md)** and explore the copy-pasteable starter kit in **[`docs/templates/`](templates/README.md)**.
