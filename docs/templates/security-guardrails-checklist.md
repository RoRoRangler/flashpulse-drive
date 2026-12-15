# Security & Formal-Methods Guardrails Checklist

Use this checklist before merging changes to destructive workflows, IPC bridges, file operations, or credential handling.

## 1. Simplification & Atomic Separation (Be Quieter First)
- [ ] Unnecessary crates (`regex`, `once_cell` vs std `LazyLock`/`OnceLock`) and avoidable `unsafe` FFI wrappers (`libc::statvfs` vs `rustix::fs::statvfs`) are removed to shrink the Trusted Computing Base.
- [ ] All invariant decisions (path guards, token/FSM transitions, bounds math, SSRF/header validation, privacy redaction) live in a pure, zero-GUI Rust crate (`*-core`).
- [ ] OS command execution, filesystem traversal, and UI confirmation live strictly in thin adapters calling into the pure core.
- [ ] OS queries used in safety firewalls are wrapped behind a small trait so fault-injection tests can simulate corrupt output, exit failures, and identity drift.

## 2. Formal Methods, Concurrency Seams & Test Strength
- [ ] Every symbolic proof target uses a zero-allocation core (`no format!`, `no String`, `no Vec`) with an explicit `#[kani::unwind(N)]` bound.
- [ ] State machines (`WorkerCoordinator`, approval tokens) prove monotonic progression and single-use destruction (`slot.take()` before validation) in `Kani` AND across all thread schedules in `Loom` (`RUSTFLAGS="--cfg loom"`).
- [ ] Privacy/masking helpers carry 2-safety non-interference proofs (`redact(a) == redact(b)`) so middle bytes and length differences cannot leak.
- [ ] Async multi-actor handoffs with hardware hot-plug or TTL expiry are documented in TLA+ (`docs/formal/`).
- [ ] Floating-point math guards against `NaN` / `±Inf` and tests monotonic laws via `proptest`.
- [ ] Any custom `unsafe` or raw pointer arithmetic runs under `cargo +nightly miri test` with cross-thread drop coverage.
- [ ] Security modules survive local mutation testing (`cargo mutants`) with zero surviving policy-bypass mutants, and untrusted parsers have `fuzz/` harnesses.

## 3. Filesystem, Device & Privilege Fail-Closed Guards
- [ ] Both raw paths (pre-syscall) and canonicalized paths (post-syscall) are checked against protected roots, prefixes, and `$HOME` boundaries.
- [ ] Destructive/recovery lookups inspect leaves via `symlink_metadata` / `O_NOFOLLOW` + `create_new(true)` rather than following leaf symlinks.
- [ ] Cross-volume operations verify `src.dev() != dest.dev()` before writing.
- [ ] Privileged system invocations pass arguments cleanly via `argv` arrays (`on run argv` for AppleScript, `/usr/bin/pkexec` on Linux), never shell-interpolated strings and never `chmod 666`.

## 4. Secrets, Supply Chain & Repository Hygiene
- [ ] Secrets reside exclusively in the OS keychain/secret store—never SQLite, logs, environment dumps, or command-line arguments.
- [ ] Outbound custom URLs require `https://`, reject embedded userinfo, and block loopback, link-local, RFC1918, and IPv4-mapped IPv6 SSRF ranges.
- [ ] Supply-chain policy (`deny.toml` via `cargo deny check`) and `npm audit --omit=dev --audit-level=high` report zero unpatched CVEs.
- [ ] UI templates forbid raw `{@html` sinks and ship under a restrictive CSP.
- [ ] Screenshots and docs are stripped of EXIF/XMP metadata and scanned locally for personal paths, drive labels, IDs, and local tool paths before pushing.
