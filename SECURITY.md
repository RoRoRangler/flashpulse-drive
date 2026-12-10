# Security Policy & Threat Model

FlashPulse Drive is engineered as a high-integrity, local-first macOS storage analyzer, flash-health companion, and Direct-I/O diagnostics lab. Because the application interacts directly with raw volume file systems, administrative utility subcommands (`newfs_exfat`, `trimforce`), and native cryptographic storage mechanisms, security, data integrity, and strict privilege containment are foundational principles.

---

## Supported Versions

| Version | Supported |
| :--- | :--- |
| `v2026.12.x` (`2026.12.1`) | Yes |
| `< v2026.12.0` | No |

---

## Threat Model & Security Architecture

FlashPulse Drive operates under a zero-implicit-trust architecture:

1. **APFS Physical-Store & Boot-Disk Firewall**:
   - The format guard refuses boot disks backing `/` or `/System/Volumes/Data` and rejects unresolved or inconsistent APFS physical-store information. Formatting requires a single-use backend approval token scoped to the operation and target. The backend checks the exit status of `diskutil unmount` and revalidates the BSD device and stable identity before invoking the formatter.
   - Cross-volume forensic recovery operations validate `file_type().is_file()`, `!is_symlink()`, and `st_dev` attributes to ensure file carving and recovery sweeps never cross volume mount boundaries or corrupt unrelated file systems.

2. **Zero `chmod 666` & Least-Privilege IPC**:
   - The frontend Svelte UI runs inside a sandboxed Tauri v2 webview with a strict Content Security Policy (CSP) and zero `{@html` template injection sinks.
   - Privileged macOS commands (`newfs_exfat`, `trimforce`, volume unmounting) are never executed directly from the webview. They route through audited Tauri IPC commands invoking validated Rust routines (`O_NOFOLLOW` temp file probes, `create_new(true)` guards, and single-use scoped `osascript` `on run argv` / `quoted form of` elevation without weakening `/dev/rdisk*` permissions).

3. **Keychain-Only BYOK & Secrets Management**:
   - Optional Cloud AI advisor integration (supporting TypeSafe JEV `api.typesafe.ai`, SubQ `subq.ai`, Cloudflare Clef, or custom HTTPS endpoints) stores API keys **exclusively in the native macOS Keychain** (`security -i` stdin).
   - Keys are **never** persisted to SQLite cache databases (legacy plaintext columns are scrubbed), **never** logged to disk, and **never** passed via CLI argument vectors (`ps aux`). Outbound `curl` requests read the `Authorization` header from a short-lived `0600` temporary config file, and custom endpoints are checked by `validate_https_endpoint` against non-HTTPS schemes and SSRF ranges.

4. **Memory Safety & Direct-I/O Forensic Hygiene**:
   - Direct-I/O `F_NOCACHE` stress tests and cluster sweep labs use `flashpulse_core::AlignedBuffer` (4096-byte aligned heap allocations with matching `Layout` deallocation and safe `size == 0` handling) and `WorkerCoordinator` single-writer cancellation/thermal-abort FSMs.

---

## Independent Verification & Attestation

All security invariants, memory-safety checks, and hygiene gates can be verified independently from the repository root using:

```bash
./scripts/verify-all.sh
```

### Always-On CI & Mandatory Verification Gates

These checks run automatically on every pull request in `.github/workflows/ci.yml` and as required steps in `./scripts/verify-all.sh`:

| Gate | Command | What It Attests |
| :--- | :--- | :--- |
| **Formatting & Lints** | `cargo fmt --all -- --check`<br>`cargo clippy --workspace --all-targets -- -D warnings` | Zero formatting drift and zero compiler/Clippy warnings across `crates/flashpulse-core` and `src-tauri/`. |
| **Rust Unit, Property & Fault-Injection Suites** | `cargo test --workspace` | **151 passing tests** (**55** in `flashpulse-core` incl. `proptest` property tests across all **9** modules, **7 `MockDiskRunner` plist fault-injection tests**, and multithreaded `WorkerCoordinator` FSM barrier tests + **96** in `src-tauri`; 2 physical-disk tests ignored without lab hardware). |
| **CI Nightly Miri** | `cargo +nightly miri test -p flashpulse-core` | Runs automatically in CI (`ubuntu-latest` `rust-core-formal` job when core/workspace paths change) to verify strict provenance, zero UB in `AlignedBuffer` cross-thread drops, and panic-free binary carving. |
| **CI Kani Bounded Model Checking** | `cargo kani -p flashpulse-core --output-format=terse` | Runs automatically in CI (`ubuntu-latest` `rust-core-kani` job, Kani `0.68.0`) verifying **17 `#[kani::proof]` harnesses across 8 modules** (`aligned_buffer`: 2, `carving`: 3, `validation`: 3, `worker_fsm`: 1, `path_guard`: 3, `approval_fsm`: 3, `telemetry_math`: 1, `privacy`: 1). |
| **Frontend Type, Test & Build Gates** | `npm run check`<br>`npm test`<br>`npm run build` | Zero Svelte 5 / TypeScript diagnostics, passing Vitest suites, and clean production Vite bundle output. |
| **Static Security & PII Hygiene Check** | Step 9 (`python3`) in `./scripts/verify-all.sh` | Enforces 0 actual `chmod 666` command invocations, 0 `{@html` XSS sinks in `src/`, 0 `Command::new("git")` calls in Rust, 0 personal home path leaks in source/docs/`dist/`, and 0 `BrowserMock` strings in `dist/`. |

### Optional Local Formal Verification

Because `Miri` and `Kani` require specialized toolchains, `./scripts/verify-all.sh` treats them as **optional locally**: if the tool is installed, it runs and must pass; if absent, the script prints the install/run command and marks the step `SKIPPED` without masking real failures.

- **Local Miri** (optional locally, mandatory on CI):
  ```bash
  rustup toolchain install nightly --component miri
  cargo +nightly miri test -p flashpulse-core
  ```
- **Local Kani Bounded Model Checking** (optional locally, mandatory on CI — **17 `#[cfg(kani)]` harnesses** across `aligned_buffer.rs`, `carving.rs`, `validation.rs`, `worker_fsm.rs`, `path_guard.rs`, `approval_fsm.rs`, `telemetry_math.rs`, and `privacy.rs`):
  ```bash
  cargo install --locked kani-verifier && cargo kani setup
  cargo kani -p flashpulse-core --output-format=terse
  ```

For a first-principles explanation of how these proofs work and reusable starter templates, see [`docs/formal-methods-guide.md`](docs/formal-methods-guide.md) and [`docs/templates/`](docs/templates/README.md).

---

## Reporting a Vulnerability

If you discover a security vulnerability within FlashPulse Drive, please report it responsibly:

- Submit vulnerability reports only through [GitHub Private Vulnerability Reporting](https://github.com/RoRoRangler/flashpulse-drive/security/advisories/new).
- **Response Timeline**: Initial acknowledgment within 48 hours; confirmed advisories patched within 14 business days.
- **Coordinated Disclosure**: Valid reports detailing sandbox escapes, privilege escalation flaws, or data integrity risks are eligible for acknowledgment.

Please do not open public GitHub issues for unpatched security vulnerabilities.
