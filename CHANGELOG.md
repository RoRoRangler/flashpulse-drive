# Changelog

All notable changes to FlashPulse Drive will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/), and this project adheres to Semantic Versioning.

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
