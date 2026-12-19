# Changelog

All notable changes to FlashPulse Drive will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/), and this project adheres to Semantic Versioning.

---

## [v2026.12.3] - 2026-12-19

### Added
- **Cross-Platform Linux Release Pipeline (`.deb` & `.AppImage`):**
  - Added Linux bundle metadata in `src-tauri/tauri.conf.json`, local packager `scripts/build-linux.sh`, and a 3-job `.github/workflows/release.yml` publishing macOS Universal `.dmg`, Linux `.deb`, and Linux `.AppImage` (`ubuntu-22.04` / glibc `2.35`) with unified `sha256sums.txt` and `toolchain-manifest.txt`.
- **Wave B Public CI Hardening & Deep Formal Suite:**
  - Wired `cargo-deny` and automated `TLA+` `TLC` checking (`tla2tools.jar v1.8.0` on `docs/formal/FormatProtocol.tla` — `131,051` states generated, `14,440` distinct states, `0` errors) into `.github/workflows/ci.yml`.
  - Added `.github/workflows/formal-deep.yml` (weekly Sunday + manual `workflow_dispatch`) running all 4 `cargo-fuzz` targets (`4.12M+` smoke runs, `0` crashes) and `cargo-mutants` across `approval_fsm`, `worker_fsm`, and `privacy` (`67` tested: `62` caught, `5` unviable, `0` missed).
- **SD Intel Deduplication & Cross-App Playbook:**
  - Extracted zero-alloc SD MID/controller decoding and `parse_hex_pair` into `crates/flashpulse-core/src/sd_intel.rs` (re-exporting `compute_crc7`, adding 2 Kani proofs → **26/26 verified harnesses**).
  - Published plain-language cross-app guide [`docs/secure-app-playbook.md`](docs/secure-app-playbook.md) covering both desktop/CLI and web/edge/WASM security seams.

### Changed & Fixed
- **Outer OS-Layer Modularization (`src-tauri/`):** Split all 5 largest modules along real OS/domain seams (`format_lab/`, `commands/util/`, `health/`, `commands/sd_card/`, `scanner/`) with zero Tauri IPC path changes.
- **Security Fix (`cargo-fuzz` catch):** Hardened `validate_raw_deletion_path` in `crates/flashpulse-core/src/path_guard.rs` to reject `PROTECTED_SYSTEM_ROOTS` (e.g. `"/"`, `"///"`, `"/System"`) even when paired with a mismatched canonical path.
- **Test & Model Fixes:** Fixed `aligned_buffer::tests::prop_aligned_buffer_invariants` 1-byte tail overwrite (`if size > 1`), fixed `FormatProtocol.tla` record-vs-string equality using `NoApproval`, and resolved Linux `#[cfg(target_os = "linux")]` imports across the split modules.

---

## [v2026.12.2] - 2026-12-15

### Added
- **Native Linux Open-Source Support (`#[cfg(target_os = "linux")]`):**
  - Added Linux block-device and partition byte scanners (`check_linux_block_device_bytes`, `check_linux_partition_bytes`), `LinuxDiskCommandRunner` (`lsblk -J` + `findmnt`), recursive LUKS/LVM/MD RAID/Btrfs boot-root isolation, `O_DIRECT | O_NOFOLLOW` stress testing, `/sys/block/mmcblk*` SDHCI CID/CSD forensics, `libsecret` (`secret-tool` stdin) keyring storage, `mkfs.exfat` + `/usr/bin/pkexec` format elevation, and `Rust Linux Workspace (Ubuntu)` CI coverage.
- **Wave A Formal Methods, Concurrency & Supply-Chain Tightening:**
  - Expanded Kani bounded model checking to **24 verified harnesses (`0` failures)** — adding `proof_validate_tm_snapshot_byte_scanner` and **3 2-safety information-flow / non-interference proofs** (`privacy.rs`).
  - Added **Loom** exhaustive concurrency model checking (`worker_fsm.rs`, `approval_fsm.rs`, `3/3` interleaving models verified in `scripts/verify-all.sh` and CI).
  - Added asynchronous cross-layer **TLA+ protocol specification** (`docs/formal/FormatProtocol.tla`, `FormatProtocol.cfg`, `docs/formal/README.md`).
  - Added **4 continuous `cargo-fuzz` libFuzzer targets** (`fuzz/`), supply-chain policy (`deny.toml` via `cargo deny check`), `npm audit --omit=dev` gating, and local `cargo-mutants` hardening (cutting surviving security-core mutants from `65 → 11` across `270` mutants, with `0` missed in `approval_fsm`, `worker_fsm`, and `privacy`).
  - Expanded plain-language educational guides and future-app playbook across [`docs/formal-methods-guide.md`](docs/formal-methods-guide.md), [`docs/atomic-architecture-blueprint.md`](docs/atomic-architecture-blueprint.md), and [`docs/templates/`](docs/templates/README.md).

### Changed & Hardened
- **Trusted Computing Base (TCB) & Surface-Area Reduction:**
  - Removed `regex` and `once_cell` workspace-wide (`flashpulse-core` now has only **3 runtime dependencies**: `plist`, `serde`, `serde_json`; `src-tauri` uses `std::sync::{LazyLock, OnceLock}`).
  - Eliminated all `4` raw `unsafe { libc::statvfs }` blocks in `src-tauri/` in favor of safe `rustix::fs::statvfs`.
  - Removed `chrono` (replacing `RUSTSEC-2026-0543` with `time` + `SystemTime`), `walkdir` (consolidated onto `jwalk`), and `scopeguard` (replaced with tiny zero-`unsafe` RAII helper in `util.rs`).
  - Upgraded `rusqlite` to `0.44` (patching SQLite `CVE-2026-119375` / `RUSTSEC-2026-0459`) alongside `rustix 1.1.6`, `serde_json 1.0.157`, `tokio 1.54.2`, and `url 2.5.9`, leaving **zero** ignored direct advisories in `deny.toml`.

---

## [v2026.12.1] - 2026-12-10

### Added
- **Expanded Formal Verification Core (`crates/flashpulse-core`, 9 Pure-Rust Modules & 18 Fast `#[kani::proof]` Harnesses)**:
  - Added `path_guard.rs` (4 single-buffer Kani proofs + `proptest`): atomizes zero-alloc raw/canonical deletion guards (17 protected roots, 14 prefixes, top-level `$HOME`, case-insensitive `Keychains`), recovery destination guards, and flat recovery filename sanitization.
  - Added `approval_fsm.rs` (3 Kani proofs + `proptest`): unifies production & Kani on a single generic `consume_approval_generic` single-use 60s TTL FSM (zero model-vs.-production drift), `FormatRunner` 3× revalidation ordering (`guarded_format`), and bounds-safe `sample_block_index`.
  - Replaced `regex::Regex` in `validation.rs` BSD device/partition guards with zero-alloc byte scanners (`check_bsd_device_bytes`, `check_bsd_partition_bytes`) and added a Kani proof covering the exact production partition guard.
  - Added `privacy.rs` (1 Kani proof + `proptest`): atomizes BYOK volume label redaction, recursive JSON credential stripping, and masked API key preview slicing.
  - Moved `DetectedSignature` & `detect_signature_from_bytes` (25+ binary container/RAW signatures) into `carving.rs` under Miri & `proptest` fuzzing.
  - Added `telemetry_math.rs` (1 Kani proof + 4 `proptest` suites): atomizes SMART composite health scoring (`0..=100`), factory dielectric bounds, thermal delta saturation, and `NaN`/`±Inf`-sanitized Arrhenius retention modeling.
- **First-Principles Formal Methods Playbook & Reusable Starter Kit (`docs/`)**:
  - Added [`docs/formal-methods-guide.md`](docs/formal-methods-guide.md) explaining the 6-Rung Verification Ladder, how `Kani` (CBMC) and `Miri` work, real bugs caught during formalization, and Kani SAT-blowup avoidance lessons (including a real CI timeout postmortem).
  - Added [`docs/atomic-architecture-blueprint.md`](docs/atomic-architecture-blueprint.md) detailing our Atomization Rubric & Anti-Ravioli Stopping Criteria, generic monomorphization for zero model drift, OS trait seams, and fail-closed security guardrails.
  - Added [`docs/templates/`](docs/templates/README.md) with copy-pasteable Rust pure-core, GitHub Actions formal CI, local verifier script, and pre-release security checklist templates.

### Fixed & Refactored
- Folded 5 single-caller micro-helper files (`6–17` LOC each) back into their parent Svelte components to eliminate UI ravioli indirection.
- Eliminated `i64 -> i32` truncation/overflow risk in `calculate_health_score` using `saturating_mul` in `i64` space.
- Eliminated potential remainder-by-zero panic in sweep probe offset indexing (`sample_block_index`).
- Sanitized non-finite (`NaN`/`±Inf`) temperatures and `rated_pe == 0` boundaries in `compute_arrhenius_metrics`.
- Synced exact test, Miri, and Kani harness counts across `README.md`, `ARCHITECTURE.md`, `SECURITY.md`, and `CONTRIBUTING.md`.

---

## [v2026.12.0] - 2026-12-02

### Added
- **Drag-and-Drop macOS `.dmg` Packaging (`scripts/build-dmg.sh`)**:
  - Added `scripts/build-dmg.sh` (with `--skip-verify` flag and automatic `--no-sign` fallback when `APPLE_SIGNING_IDENTITY` is unset) to bundle distributable `.app` and drag-and-drop `.dmg` installers and print SHA-256 checksums for GitHub Releases.
  - Added 30-second drag-and-drop installation and Gatekeeper instructions to `README.md` and `HELP.md`.
- **Blackmagic-Simple Overview & Native macOS Help Experience**:
  - Streamlined Overview landing UX with a 1-click speed test, 4 plain-language feature cards (Storage Map, Drive Health, Deep Clean, File Recovery), and plain-English readiness badges, keeping advanced silicon forensics and stress labs cleanly tucked away until needed.
  - Native macOS Help menu integration (`Start Here`, `Security & Verification`, and `Inspect Advisor Telemetry Log`) paired with in-app `Start Here` and `Security & Verification` guides.
- **Live Advisor Telemetry Inspector (Sent & Received)**:
  - Added a live telemetry inspector inside **Decision Advisor** (`⌘J`) and via macOS **Help → Inspect Advisor Telemetry Log** showing verbatim Sent & Received JSON payloads, confirming `volume_name` redaction and zero API key logging, with one-click copy and clear controls.
- **Open-Source Governance & Hardening**:
  - Added comprehensive `README.md`, `SECURITY.md`, `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, and `ARCHITECTURE.md`.
  - Added GitHub Actions CI workflows (`ci.yml`) covering frontend checks, Rust workspace tests, clippy lints, and nightly Miri memory-safety verification.
  - Added GitHub Actions Release workflows (`release.yml`) for automated macOS Universal Binary building, signing, notarization, and checksum generation.
  - Added GitHub issue templates (`bug_report.md`, `feature_request.md`) and pull request template.
- **Robust Storage & Diagnostic Engine**:
  - Instant SQLite-cached storage map and deep volume analysis.
  - Silicon health diagnostics & SD card forensics.
  - Direct-I/O `F_NOCACHE` stress testing and cluster sweep lab using safe Rust `AlignedBuffer` abstractions.
  - Forensic file recovery with cross-volume `st_dev` protection.
- **Privacy & BYOK Architecture**:
  - 100% offline-first default with deterministic silicon heuristics.
  - Optional BYOK cloud advisor supporting TypeSafe JEV (`api.typesafe.ai`), SubQ (`subq.ai`), Cloudflare Clef, or custom HTTPS endpoints.
  - Secure credential storage backed exclusively by native macOS Keychain (zero plaintext SQLite persistence).

### Changed
- Track `Cargo.lock` in git for reproducible desktop app builds.
- Rebranded completely from DriveDuster to **FlashPulse Drive**.
