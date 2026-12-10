# Contributing to FlashPulse Drive

Thank you for your interest in contributing to FlashPulse Drive! We welcome pull requests, bug reports, feature suggestions, and security disclosures from the open-source community.

---

## Code of Conduct

By participating in this project, you agree to abide by our [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md). Please report unacceptable behavior privately through [GitHub Private Vulnerability Reporting](https://github.com/RoRoRangler/flashpulse-drive/security/advisories/new) (choose "Code of Conduct report" in the title) or by contacting @RoRoRangler on GitHub.

---

## Getting Started

1. **Prerequisites**:
   - macOS 13+ (Sonoma or Sequoia recommended for full APFS / IOKit telemetry support).
   - Node.js 22+ & npm.
   - Rust 1.100.1+ (with nightly for Miri and `kani-verifier` for optional local bounded model checking).
   - Tauri v2 CLI requirements.

2. **Clone & Setup**:
   ```bash
   git clone https://github.com/RoRoRangler/flashpulse-drive.git
   cd flashpulse-drive
   npm ci
   ```

3. **Running in Development**:
   - **Browser Mock Mode**: `npm run dev` (runs Vite dev server with zero-backend storage mock).
   - **Tauri Native Dev**: `npm run tauri dev` (boots the macOS app shell backed by `crates/flashpulse-core`).

---

## Development Workflow & Code Quality Standards

FlashPulse Drive enforces strict quality gates across both frontend and Rust backend:

1. **Rust Core (`crates/flashpulse-core`)**:
   - Format: `cargo fmt --all -- --check`
   - Lint: `cargo clippy --workspace --all-targets -- -D warnings`
   - Test: `cargo test --workspace`
   - Formal Verification: `proptest` property suites, `cargo +nightly miri test -p flashpulse-core`, and `cargo kani -p flashpulse-core` (**18 `#[kani::proof]` harnesses**).
   - One-Command Gate: `./scripts/verify-all.sh` (runs all checks above plus static security & PII hygiene checks).

> New to formal verification or Pure Core / Imperative Shell atomization? Read **[`docs/formal-methods-guide.md`](docs/formal-methods-guide.md)**, **[`docs/atomic-architecture-blueprint.md`](docs/atomic-architecture-blueprint.md)**, and **[`docs/templates/`](docs/templates/README.md)** before adding new safety invariants.

2. **Frontend (`src/` & Svelte 5)**:
   - Type Check: `npm run check` (svelte-check)
   - Test: `npm test` (vitest)
   - Build: `npm run build`

---

## Submitting Pull Requests

1. Fork the repository and create your feature branch from `main` (`git checkout -b feature/amazing-feature`).
2. Adhere strictly to assigned file lanes and architectural boundaries (`crates/flashpulse-core` for pure algorithms, `src-tauri` for IPC, `src/` for Svelte 5 UI).
3. Ensure all CI checks pass locally (`cargo test`, `npm test`, `npm run check`).
4. Open a Pull Request with a clear description of the problem solved, testing methodology, and screenshots/recordings if modifying UI layouts.
