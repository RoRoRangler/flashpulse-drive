# High-Integrity Starter Kit & Templates

Copy-pasteable templates distilled directly from FlashPulse Drive's verification architecture. Use these when bootstrapping a new CLI, desktop backend, or systems tool that handles irreversible I/O, OS commands, raw memory, or sensitive credentials.

---

## Included Templates

| File | What It Gives You |
| :--- | :--- |
| [`starter-core-lib.rs`](starter-core-lib.rs) | Complete Pure Core Rust module showing the **Zero-Alloc Verdict Core + Rich Wrapper**, **OS Trait Seam**, `#[cfg(kani)]` symbolic proof harnesses, `proptest!` property fuzzing, and `Miri`-safe unit tests. |
| [`starter-ci-formal.yml`](starter-ci-formal.yml) | Path-gated GitHub Actions workflow running `rustfmt`, `clippy -D warnings`, `cargo test`, `cargo +nightly miri test`, and `cargo kani` without burning heavy runners on docs-only commits. |
| [`starter-verify-all.sh`](starter-verify-all.sh) | One-command local verifier running formatting, strict lints, unit/property tests, optional local Miri/Kani, and a Python static security/PII gate. |
| [`security-guardrails-checklist.md`](security-guardrails-checklist.md) | Pre-release checklist covering fail-closed validation, symlink/TOCTOU defense, privilege containment, secret isolation, and Kani/Miri readiness. |

---

## 10-Minute Setup in a New Project

1. **Isolate a pure core crate:**
   ```bash
   cargo init --lib crates/my-core
   ```
   Keep UI frameworks, async runtimes, databases, and direct `Command::new` calls out of `crates/my-core`.
2. **Copy `starter-core-lib.rs`** into `crates/my-core/src/lib.rs` (add `proptest = "1"` under `[dev-dependencies]` and `[lints.rust] unexpected_cfgs = { level = "warn", check-cfg = ['cfg(kani)'] }` in `Cargo.toml`).
3. **Copy `starter-ci-formal.yml`** to `.github/workflows/ci-formal.yml` and replace `my-core` / `my-app` with your crate names.
4. **Copy `starter-verify-all.sh`** to `scripts/verify-all.sh`, run `chmod +x scripts/verify-all.sh`, and make it your pre-push check.
5. **Audit against [`security-guardrails-checklist.md`](security-guardrails-checklist.md)** before shipping any destructive or privileged feature.

Read **[`docs/formal-methods-guide.md`](../formal-methods-guide.md)** and **[`docs/atomic-architecture-blueprint.md`](../atomic-architecture-blueprint.md)** for the first-principles theory behind every piece in this folder.
