# FlashPulse Drive

> **Native Apple Silicon & macOS storage analyzer, flash-health companion, and Direct-I/O diagnostics lab.**

![Target Platform](https://img.shields.io/badge/Target-Apple%20Silicon%20(M1--M4)%20%26%20macOS%2013%2B-0071e3?style=flat-square&logo=apple)
![Universal Binary](https://img.shields.io/badge/Build-Universal%20(arm64%20%2B%20x86__64)-555?style=flat-square&logo=apple)
![Rust Core](https://img.shields.io/badge/Rust-flashpulse--core-orange?style=flat-square&logo=rust)
![Svelte 5](https://img.shields.io/badge/Svelte-5%20Runes-red?style=flat-square&logo=svelte)
![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-green?style=flat-square)

---

## Install in 30 Seconds (Drag & Drop)

1. Download the latest `FlashPulse Drive_<version>_aarch64.dmg` (Apple Silicon) or `universal.dmg` from **[GitHub Releases](https://github.com/RoRoRangler/flashpulse-drive/releases)**.
2. Double-click the `.dmg` and drag **FlashPulse Drive** into your **Applications** folder.
3. Open **FlashPulse Drive** from **Applications**.

> **macOS Gatekeeper Note:** Developer ID signed and notarized releases open directly with no warning. For unsigned community/local builds, macOS may prompt on first launch — simply **right-click (or Control-click) → Open**, or run `xattr -dr com.apple.quarantine "/Applications/FlashPulse Drive.app"` in Terminal.

---

## Target Platform

> **Built Specifically for Apple Silicon (M1–M4) & macOS 13+ (Ventura, Sonoma, Sequoia)**
>
> FlashPulse Drive is engineered from the ground up around macOS storage primitives: **Apple Fabric NVMe SMART** telemetry, **4096-byte page-aligned `F_NOCACHE` DMA Direct-I/O** benchmarking, **IOKit** SD/USB bus & register inspection, **APFS Physical Store** resolution (`diskutil info -plist`), **`tmutil`** local snapshot management, and **macOS Keychain** secret isolation.
>
> Intel (`x86_64-apple-darwin`) Macs are also supported via **Universal Binary CI releases** (`.github/workflows/release.yml`). Interested in Linux? See [Linux Open-Source Port Feasibility](#linux-open-source-port-feasibility) below.

---

## Overview

**FlashPulse Drive** is a local-first macOS desktop utility built for creators, systems engineers, and storage-conscious Mac users who want clear visibility into SSD wear, SD card authenticity, volume space usage, and real physical throughput without background daemons or telemetry leaks.

### Simple by Default, Powerful When You Need It

Opening **FlashPulse Drive** greets you with an instant, Blackmagic-style **1-click speed test** alongside **4 clear, plain-language cards** (**Storage Map**, **Drive Health**, **Deep Clean**, and **File Recovery**) with readiness badges so anyone can understand their Mac's storage in seconds. Advanced silicon forensics, Direct-I/O `F_NOCACHE` stress labs, and ExFAT cluster sweeps stay cleanly tucked away until you plug in an external drive or choose to open them.

### Key Capabilities

- **Instant SQLite-Cached Storage Map**: Single-pass parallel directory scanner (`jwalk` + `rayon`) with physical-block accounting (`st_blocks * 512`), APFS firmlink pruning, and `(st_dev, st_ino)` hard-link deduplication.
- **Silicon Health & SD Card Forensics**: Inspects Apple Fabric / NVMe SMART attributes, wear-leveling indicators, SD CRC7/CID registers, and flash endurance estimates.
- **Direct-I/O `F_NOCACHE` Stress & Cluster Sweep Lab**: Measures physical flash throughput and latency bypassing the macOS unified buffer cache using page-aligned `AlignedBuffer` allocations and thermal-aware throttling (`WorkerCoordinator`). **Fast Silicon Sweep** is non-destructive by default. Physical `newfs_exfat` partition reformatting is **Experimental**, is available only on removable drives, and erases all data on the target after triple confirmation.
- **Forensic File Recovery**: Carves embedded JPEGs and recovers files with strict `file_type().is_file()`, `!is_symlink()`, and cross-volume `st_dev` guards.
- **System Hygiene Tools**: Surfaces oversized caches, duplicate files (`xxh3` / `sha256`), and local `tmutil` Time Machine snapshots with validated snapshot names.

---

## Privacy, Offline-First Default & Multi-Provider BYOK

FlashPulse Drive is **100% free and offline by default**. All disk scans, SMART diagnostics, cluster sweeps, SD forensics, and deterministic silicon health scoring run locally with zero network connections and zero accounts required.

### Optional Multi-Provider BYOK (Bring Your Own Key) Advisor

If you choose to configure an optional API key in **AI Advisor Settings**, FlashPulse Drive supports four HTTPS endpoints:

| Provider | Endpoint | Status |
| :--- | :--- | :--- |
| **TypeSafe JEV** | `https://api.typesafe.ai/v1/systemone` | Built-in preset |
| **SubQ Decision Engine** | `https://api.subq.ai/v1/evaluate` | Built-in preset (`subq.ai`) |
| **Cloudflare Clef / Worker** | User-configured `https://...` Worker URL | Built-in preset (SSRF-checked) |
| **Custom HTTPS** | Any custom `https://...` endpoint | User-defined (SSRF-checked) |

> **Disclosure:** TypeSafe JEV is an independent third-party service with no affiliation to the FlashPulse Drive author. It is one of several equal options and is never contacted unless you add a key.

**What you gain by adding a key:**
- AI-synthesized storage health interpretations combining SMART wear metrics, thermal throttling behavior, and benchmark curves.
- Contextual cleanup and ExFAT cluster-sizing recommendations tailored to your workload.
- Plain-language anomaly explanations when SD cards or external NVMe enclosures show counterfeit or degraded behavior.

**Security guarantees when BYOK is enabled:**
- Keys are stored **exclusively in the native macOS Keychain** (`security -i` via stdin) and never persisted in SQLite or logs (any legacy plaintext column is scrubbed automatically).
- Keys are **never passed on the command line** (hidden from `ps aux`); outbound `curl` probes read the `Authorization` header from a short-lived `0600` temporary config file.
- Custom endpoints are validated by `validate_https_endpoint` to enforce `https://` and block loopback/private/link-local SSRF targets.
- Volume labels and personal directory paths are redacted before telemetry leaves your Mac.

### Live Advisor Telemetry Inspector (Sent & Received)

Don't take privacy claims on faith — verify every byte yourself inside **Decision Advisor** (`⌘J`) or directly from the native macOS menu bar (**Help → Inspect Advisor Telemetry Log**):

- **Verbatim Sent & Received JSON**: Inspect the exact outbound request payload and inbound advisor response side by side.
- **Verify `volume_name` Redaction**: Confirm that real disk labels and personal paths are redacted before leaving your Mac.
- **Verify Zero API Key Logging**: Confirm that Keychain-backed API keys and `Authorization` headers never appear anywhere in the inspector or local logs.
- **Copy or Clear Anytime**: Copy the sanitized JSON exchange for your own audit or clear the in-session log with one click.

---

## Permissions Transparency Table

Every permission prompt in the app explains **(1) why we ask**, **(2) what features you gain**, and **(3) how to turn it off later**:

| Permission | Why We Ask | Features Unlocked | How to Turn Off / Revoke |
| :--- | :--- | :--- | :--- |
| **Full Disk Access** | Required by macOS TCC to read protected application/system directories and APFS volume metadata for accurate size accounting. | Complete Storage Map, Deep Clean & Hygiene scans | `System Settings > Privacy & Security > Full Disk Access` -> toggle off **FlashPulse Drive**. |
| **Removable Volumes** | Required by macOS TCC to enumerate, probe, and read/write external USB drives and SD/CFexpress card readers under `/Volumes`. | SD Card Forensics, Direct-I/O Stress Lab, Format & Cluster Sweep Lab, File Recovery | `System Settings > Privacy & Security > Files and Folders` -> toggle off **Removable Volumes** (or eject the drive). |
| **Single-Use Admin Elevation** | Required by macOS to execute privileged disk utilities (`newfs_exfat`, `trimforce`) on raw removable partitions without weakening `/dev/rdisk*` permissions. | ExFAT Cluster Formatting & TRIM execution | Explicit macOS Touch ID / password prompt per action; cancel anytime — no background daemon or persistent root helper is installed. |
| **Optional Network / Keychain** | Required only if you opt into the optional BYOK AI Advisor and save a provider key. | Cloud-assisted diagnostic explanations & recommendations | Remove the key in **AI Advisor Settings** (which deletes the macOS Keychain entry) and/or delete the item in **Keychain Access**. |

---

## Formal Methods, First-Principles Security & How to Check Our Work

### What This Means for Your Data

Storage utilities sit one mistake away from corrupting a boot partition or leaking private filesystem paths. Rather than scattering ad-hoc regexes across Tauri commands, FlashPulse Drive concentrates its safety-critical logic inside a pure, zero-GUI Rust crate — **`crates/flashpulse-core`** — which **`src-tauri/` calls directly as a single source of truth**:

- **Your boot disk stays firewalled**: Every removable-drive check resolves APFS container physical backing stores back to their physical whole disks before allowing format or sweep commands.
- **No memory corruption during Direct-I/O**: Page-aligned buffers (`AlignedBuffer`) are proven free of allocator mismatches, out-of-bounds reads, and zero-size dangling-pointer UB.
- **No silent worker races**: Stress-test cancellation and thermal throttling follow a monotonic finite-state coordinator (`WorkerCoordinator`) tested under multithreaded barrier contention.

### Real Development & Adversarial Audit Story (Git History)

Across **54+ commits over 13 active engineering days (Sep 2 – Dec 1, 2026)**, we ran dedicated multi-pass adversarial security and architecture audits (`7a3cb53`, `eb1c4b8`, and earlier P0 hardening passes) specifically hunting for failure modes common in modern AI-assisted codebases:

1. **`chmod 666` raw disk permission leak**: Replaced temporary `chmod 666` on `/dev/rdisk*` devices with a single scoped elevated `osascript` call (`on run argv` + `quoted form of`), keeping raw device permissions intact.
2. **APFS synthesized-container `disk3 -> disk0s2` bypass**: Closed a bypass where a synthesized APFS container disk ID (e.g., `disk3`) differed from `disk0`; `collect_boot_backing_disks` and `extract_apfs_backing_whole_disks_from_dict` now traverse `APFSPhysicalStores`, `ParentWholeDisk`, and `APFSContainerReference` to block every physical/container disk backing `/` or `/System/Volumes/Data`.
3. **Dead file-vs-directory recovery guard**: Hardened `commands/recovery.rs` with strict `file_type().is_file()`, `!is_symlink()`, and cross-volume `st_dev` verification so directory or symlink entries cannot trigger unintended cross-mount reads or writes.
4. **`AlignedBuffer` allocator-mismatch UB**: Fixed allocator layout mismatches and zero-size pointer handling by extracting `AlignedBuffer` into `crates/flashpulse-core/src/aligned_buffer.rs` with identical `Layout` allocation/deallocation and a `PageAlignedMarker` for `size == 0`.
5. **`ps aux` key exposure + plaintext SQLite mirror**: Removed API keys from CLI arguments (replaced with `0600` temporary `curl -K` config files), scrubbed legacy plaintext SQLite storage, and isolated credentials strictly inside macOS Keychain.
6. **5× scanner double-counting**: Eliminated inflated macOS APFS space totals (`925a7e8`, `7a3cb53`) using physical block clamping (`st_blocks * 512`), `(st_dev, st_ino)` hard-link deduplication, and firmlink / `/Volumes` boundary pruning.
7. **Tautological tests**: Replaced vacuous self-asserting checks with real invariant suites (`proptest`, `MockDiskRunner` plist fault-injection tests, multithreaded `WorkerCoordinator` contention tests, and `vitest` frontend specs).

### Check Our Work Yourself

Run the full verification suite locally with one command:

```bash
./scripts/verify-all.sh
```

Here is an honest breakdown of what runs automatically on **every PR / CI** versus what is **optional locally**:

| Check | Command | Scope & Coverage | Where It Runs |
| :--- | :--- | :--- | :--- |
| **Rust Formatting** | `cargo fmt --all -- --check` | Workspace-wide formatting consistency | Every PR (CI) + `verify-all.sh` |
| **Strict Lints** | `cargo clippy --workspace --all-targets -- -D warnings` | Zero-warning lint policy across core, backend & tests | Every PR (CI) + `verify-all.sh` |
| **Rust Test Suite** | `cargo test --workspace` | Unit tests, **11 `proptest` property tests across 4 modules**, **7 `MockDiskRunner` plist fault-injection tests**, and multithreaded `WorkerCoordinator` FSM barrier tests | Every PR (CI) + `verify-all.sh` |
| **Miri UB Analyzer** | `cargo +nightly miri test -p flashpulse-core` | Strict provenance, `AlignedBuffer` drop/cross-thread safety, zero-UB byte carving | **Every PR on CI** (Ubuntu `rust-core-formal`) + `verify-all.sh` when nightly+miri is installed (otherwise cleanly marked `SKIPPED`) |
| **Svelte Type Check** | `npm run check` | Full TypeScript & Svelte 5 rune diagnostics (`svelte-check`) | Every PR (CI) + `verify-all.sh` |
| **Frontend Tests** | `npm test` | `vitest` behavioral & schema/type unit tests | Every PR (CI) + `verify-all.sh` |
| **Production Build** | `npm run build` | `vite build` production bundle verification | Every PR (CI) + `verify-all.sh` |
| **Static Security & PII Hygiene** | `python3` gate in `./scripts/verify-all.sh` | Verifies 0 `chmod 666` command invocations, 0 `{@html` XSS sinks in `src/`, 0 `Command::new("git")` in Rust, 0 personal home paths, and 0 `BrowserMock` contamination in `dist/` | `verify-all.sh` (local & release audit) |
| **Kani Bounded Model Checking** | `cargo kani -p flashpulse-core` | **6 `#[cfg(kani)]` formal proofs** (buffer alignment invariants, JPEG SOI/EOI carving bounds, CRC7 `<= 0x7F`, BSD partition & APFS label guards) | **Optional local** (`verify-all.sh` runs if `cargo-kani` is installed, otherwise prints setup instructions and marks `SKIPPED`) |

To install the optional formal tools locally:

```bash
# Miri (Undefined Behavior & strict provenance)
rustup toolchain install nightly --component miri
cargo +nightly miri test -p flashpulse-core

# Kani (Bounded Model Checking)
cargo install --locked kani-verifier && cargo kani setup
cargo kani -p flashpulse-core
```

---

## Linux Open-Source Port Feasibility

**Can FlashPulse Drive be ported to Linux?**
**Yes — ~75–80% of the codebase is already cross-platform.**

- **`crates/flashpulse-core`**: 100% OS-agnostic pure Rust (already runs and passes `cargo test` + `Miri` on `ubuntu-latest` in CI).
- **UI & IPC Stack**: Tauri v2, Svelte 5, TypeScript, and ECharts run natively on Linux (WebKitGTK).
- **Core Backend Crates**: `rusqlite` (bundled SQLite), `jwalk` / `rayon` parallel scanner, `sysinfo`, `xxhash-rust`, and `sha2` already compile cross-platform.

What remains is a **focused ~1–2 week OS-adapter layer** (`LinuxDiskCommandRunner` behind `flashpulse_core::os_traits::DiskCommandRunner` plus `#[cfg(target_os = "linux")]` system probes):

| macOS Primitive (Current) | Linux Adapter Equivalent (Port Target) |
| :--- | :--- |
| `diskutil info -plist` | `lsblk -J` / `udisksctl` |
| `fcntl(F_NOCACHE)` | `open(..., O_DIRECT)` |
| `newfs_exfat` | `mkfs.exfat` (`exfatprogs`) |
| `osascript` (single-use elevation) | `pkexec` / polkit |
| macOS Keychain (`security -i`) | `libsecret` (`secret-service` / `oo7`) |
| `ioreg` / `system_profiler` | `/sys/block` + `udevadm` |
| `smartctl -j` | Identical (`smartctl -j` via `smartmontools`) |

Contributions exploring a `LinuxDiskCommandRunner` implementation are welcome — see [ARCHITECTURE.md](ARCHITECTURE.md) and [CONTRIBUTING.md](CONTRIBUTING.md).

---

## Build & Release Instructions

1. **Prerequisites**: Node.js 20+, Rust stable (plus optional `nightly` + `miri` / `cargo-kani`), macOS 13+ (Xcode Command Line Tools).
2. **Install Dependencies**:
   ```bash
   npm install
   ```
3. **Browser Development Mode (Mock Backend)**:
   ```bash
   npm run dev
   ```
4. **Tauri Native macOS Development**:
   ```bash
   npm run tauri dev
   ```
5. **Production App Bundle Only**:
   ```bash
   npx tauri build --bundles app
   ```
   *(Binary name: `flashpulse-drive`, App bundle: `FlashPulse Drive.app`)*
6. **Build a Distributable Drag-and-Drop `.dmg` Release**:
   ```bash
   ./scripts/build-dmg.sh
   ```
   Runs `./scripts/verify-all.sh` first, then builds both `.app` and `.dmg` (`npx tauri build --bundles app,dmg`), automatically passing `--no-sign` when `APPLE_SIGNING_IDENTITY` is unset (or signing when configured), and prints the generated `.dmg` path, size, and `shasum -a 256` checksum ready for GitHub Releases. Pass `--skip-verify` for fast local packaging iterations:
   ```bash
   ./scripts/build-dmg.sh --skip-verify
   ```

---

## License

You may use this software under either the [Apache License 2.0](LICENSE-APACHE) or the [MIT license](LICENSE-MIT), at your option.

The “FlashPulse Drive” name and logo are not licensed for use by forks to imply endorsement.

## Editions & Trust Center (App Store vs. Direct `.dmg`)

| Capability | Mac App Store | iOS / iPadOS App Store | Direct notarized .dmg Pro Lab |
| --- | --- | --- | --- |
| Speed test and Fast Silicon Chunk Sweep | App Sandbox Storage | App Sandbox Storage | Local speed test and removable-drive sweep |
| Storage map | Accessible folders | Accessible folders | Accessible folders and volumes |
| Raw SMART telemetry | No | No | Compatible drives |
| Exhaustive Multi-Reformat | No | No | Eligible removable media |
| Time Machine snapshot management | No | No | Local snapshots |
| Advisor | Local only | Local only | Local or optional HTTPS provider |

[Open-source Trust Center](TRUST.md) · [Privacy policy](PRIVACY.md) · [Support](SUPPORT.md)
