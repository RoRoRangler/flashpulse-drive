<div align="center">

# ⚡ FlashPulse Drive

**Fast, private, hardware-native macOS storage health, speed testing, cleanup, and SD/flash forensics — 100% offline by default.**

[![macOS 13+](https://img.shields.io/badge/macOS-13%2B%20(Apple%20Silicon%20%26%20Intel)-0071e3?style=flat-square&logo=apple)](https://github.com/RoRoRangler/flashpulse-drive/releases)
[![Universal Binary](https://img.shields.io/badge/Binary-Universal%20(arm64%20%2B%20x86__64)-555555?style=flat-square&logo=apple)](https://github.com/RoRoRangler/flashpulse-drive/releases)
[![Rust Core](https://img.shields.io/badge/Core-Rust%20%2B%20Tauri%20v2-orange?style=flat-square&logo=rust)](crates/flashpulse-core)
[![Svelte 5](https://img.shields.io/badge/UI-Svelte%205%20Runes-ff3e00?style=flat-square&logo=svelte)](src/App.svelte)
[![Formal Methods](https://img.shields.io/badge/Verified-Kani%20%2B%20Loom%20%2B%20Miri%20%2B%20TLA%2B-16a34a?style=flat-square&logo=checkmarx)](#formal-methods-adversarial-hardening--verification)
[![License](https://img.shields.io/badge/License-MIT%20OR%20Apache--2.0-2563eb?style=flat-square)](LICENSE-MIT)

[**Install**](#-install-in-30-seconds) · [**What It Does**](#-what-does-it-actually-do) · [**Visual Tour**](#-visual-tour) · [**Privacy & Permissions**](#-privacy-safety--permissions) · [**Formal Methods & Playbook**](#-formal-methods-adversarial-hardening--verification) · [**Build from Source**](#-build-from-source)

<br />

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/overview-dark.png" />
  <source media="(prefers-color-scheme: light)" srcset="docs/screenshots/overview-light.png" />
  <img src="docs/screenshots/overview-dark.png" alt="FlashPulse Drive Overview screen with 1-Click Speed Test and 4 quick-action cards" width="960" />
</picture>

<sub>Adapts automatically to macOS Dark and Light mode — zero background daemons, zero telemetry, open source.</sub>

</div>

---

## 🤔 What Does It Actually Do?

Storage tools usually fall into two extremes: overly vague "clean my Mac" apps or intimidating command-line diagnostics. **FlashPulse Drive** bridges both worlds in one native macOS app:

- **"Is this new SD card or SSD actually as fast as the label claims — or is it counterfeit?"**
  Run a 1-click physical speed test or launch a non-destructive `F_NOCACHE` endurance write test to verify sustained throughput, catch fake SLC-cache "write cliffs," and verify every written byte matches what reads back.
- **"Is my SSD or camera card starting to wear out before a trip or backup?"**
  Read hardware SMART & SD Card Identification (`CID`) registers, dielectric wear/retention estimates, and live thermal modeling on every connected drive.
- **"Where did 500 GB of my Mac's storage actually go?"**
  Map folders in seconds with accurate macOS APFS space accounting (no inflated hard-link or firmlink double-counting), safely send junk to Trash, and clean camera metadata ghosts (`.DS_Store`, `._*`).
- **"I accidentally formatted or deleted photos from an SD card — can I inspect it without writing to it?"**
  Scan trash containers, orphaned camera chunks (`LOST.DIR`, `FOUND.*`), and embedded RAW JPEGs strictly **read-only**, saving recovered files only to a separate drive.

Everything is **simple on the first screen** (1-Click Speed Test + 4 plain-language task cards) while keeping deep silicon forensics, hardware register inspection, and Direct-I/O stress labs one click away when you want them.

---

## ⚡ Install in 30 Seconds

1. Download **`FlashPulse Drive_<version>_universal.dmg`** (runs natively on **Apple Silicon M1–M4** and **Intel Macs** on macOS 13 Ventura or newer) from [**GitHub Releases**](https://github.com/RoRoRangler/flashpulse-drive/releases).
2. Double-click the `.dmg` and drag **FlashPulse Drive** into **Applications**.
3. Launch **FlashPulse Drive** from **Applications**.

> **macOS Gatekeeper Note (Unsigned Open-Source Builds):** Community builds shipped via GitHub Releases are reproducible `--no-sign` universal binaries built in GitHub Actions with `SHA-256` checksums (`sha256sums.txt`). On first launch, macOS may ask for confirmation — simply **Control-click (right-click) → Open**, or run:
> ```bash
> xattr -dr com.apple.quarantine "/Applications/FlashPulse Drive.app"
> ```

---

## 🖼️ Visual Tour

### 1. Drive Health, Wear & Hardware Telemetry
Track remaining flash endurance, cluster geometry alignment, controller bus capabilities, and unibody thermal conduction estimates in real time — adapting cleanly to macOS Dark and Light themes.

<div align="center">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/health-dark.png" />
  <source media="(prefers-color-scheme: light)" srcset="docs/screenshots/health-light.png" />
  <img src="docs/screenshots/health-dark.png" alt="Drive Health view displaying health score ring, temperature, dielectric oxide life, data retention, and ExFAT alignment banner" width="940" />
</picture>
</div>

- **Apple Fabric NVMe & Host SMART:** Reads controller wear indicators, power-on hours, and thermal headroom via macOS IOKit (and optional `smartctl`).
- **SD / USB Card Forensics (`IOKit` CID/CSD):** Extracts manufacturing date (`MDT`), vendor OID, bus mode (`UHS-I` / `UHS-II`), and optimal ExFAT allocation block sizing (`128 KB – 512 KB` for 4K/8K video and local AI weights).

---

### 2. Direct-I/O `F_NOCACHE` Stress Testing & 6 Empirical Flash Tells
Most macOS speed benchmarks measure RAM cache rather than physical flash silicon. FlashPulse Drive allocates 4096-byte page-aligned DMA buffers (`AlignedBuffer`) with `fcntl(F_NOCACHE)` and throttles safely under high load via a monotonic `WorkerCoordinator`.

<table>
  <tr>
    <td width="50%" align="center">
      <img src="docs/screenshots/stress-lab-dark.png" alt="Continuous Endurance Stress Test Lab with H2testw/F3-style bit-exact verification" />
      <br />
      <sub><b>Continuous Endurance Torture Test</b> — Multi-tier writes (`4 KB` random to `64 MB` cinema streams), buffer dropout detection, and optional H2testw/F3 bit-exact integrity verification.</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/screenshots/flash-tells-dark.png" alt="The 6 Flash Health Tells microcontroller and latency jitter diagnostics" />
      <br />
      <sub><b>6 Empirical Flash Tells</b> — Non-destructive FTL microcontroller heuristics grounded in peer-reviewed NAND failure research (ISPP jitter, wear-leveling tiering, thermal trapping).</sub>
    </td>
  </tr>
</table>

- **Fast Silicon Chunk Sweep (Non-Destructive by Default):** Benchmarks multiple cluster chunk sizes on active media **without erasing files**.
- **Cluster Sweep Reformat Lab (Experimental, External Drives Only):** Optional `newfs_exfat` sweep strictly locked behind boot-disk physical-store isolation, a 60-second single-use backend approval token, typed volume confirmation, and single-use macOS Admin elevation.

---

### 3. Storage Map, Deep Clean, Smart Tips & Read-Only Recovery
Scan entire volumes fast with SQLite delta caching, inspect real physical disk consumption, and fix removable-media quirks without risking protected files.

<table>
  <tr>
    <td width="50%" align="center">
      <img src="docs/screenshots/storage-map-light.png" alt="Storage Map in macOS Light theme with Flash Science learning card" />
      <br />
      <sub><b>SQLite-Cached Storage Map</b> — Single-pass parallel Rust scanner (`jwalk` + `rayon`) with physical-block clamping (`st_blocks * 512`), APFS firmlink pruning, and `(st_dev, st_ino)` hard-link deduplication.</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/screenshots/smart-tips-dark.png" alt="Smart Tips actionable recommendations for external SD card geometry and metadata hygiene" />
      <br />
      <sub><b>Actionable Smart Tips & Deep Clean</b> — Action-oriented diagnostics for cluster alignment, hidden macOS finder forks (`.Spotlight-V100`, `._*`), duplicate hashing (`xxh3`), and validated `tmutil` snapshots.</sub>
    </td>
  </tr>
</table>

---

### 4. Solid-State Physics & Vintage Mechanical Drive Museum
Explore why flash cells lose charge over unpowered storage time using live Arrhenius temperature modeling — or take a break inside the **Mechanical Drive Museum (1944–2026)** (`⌘⇧M`) with synthesized WebAudio actuator acoustics from punched paper tape to IBM 350 RAMAC.

<div align="center">
  <img src="docs/screenshots/dielectric-light.png" alt="Dielectric Fatigue and Quantum Tunneling Inspector modal in Light theme" width="880" />
  <br />
  <sub><b>Dielectric Fatigue & Physics Inspector (`⌘P`)</b> — Interactive tunnel-oxide retention explorer + peer-reviewed citations (`Flash Research Library`).</sub>
</div>

---

## 🔒 Privacy, Safety & Permissions

<div align="center">
  <img src="docs/screenshots/security-shield-dark.png" alt="Security Defense Shield showing 8 active guardrails and zero bypasses" width="860" />
</div>

### 100% Free & Offline by Default
All scans, SMART telemetry reads, Direct-I/O benchmarks, cluster sweeps, SD forensics, and scoring run **entirely on your Mac**. No analytics SDKs, no crash uploaders, no accounts, and zero outbound network calls by default.

<details>
<summary><b>Optional Multi-Provider BYOK (Bring Your Own Key) Advisor</b> — strictly opt-in, macOS Keychain-only, SSRF-checked</summary>

If you choose to connect an external AI advisor (`⌘J`), FlashPulse Drive supports four HTTPS endpoints:

| Provider | Endpoint | Isolation |
| :--- | :--- | :--- |
| **TypeSafe JEV** | `https://api.typesafe.ai/v1/systemone` | Built-in preset (independent third-party service) |
| **SubQ Decision Engine** | `https://api.subq.ai/v1/evaluate` | Built-in preset (`subq.ai`) |
| **Cloudflare Clef / Worker** | User-configured `https://...` URL | Validated via `validate_https_endpoint` (SSRF-blocked) |
| **Custom HTTPS** | Any private/team `https://...` endpoint | Validated via `validate_https_endpoint` (SSRF-blocked) |

- **Keychain-only storage:** API keys live strictly in the **macOS Keychain** (`security -i` via stdin), never in SQLite or logs.
- **Zero CLI argument exposure:** Outbound `curl` calls never put secrets on the process command line (reads from a short-lived `0600` config file instead).
- **Redacted telemetry + Verbatim Inspector:** Volume labels and user paths are redacted before sending; **Decision Advisor → Telemetry Log** lets you copy and verify the exact sanitized JSON exchange byte-for-byte.

</details>

### Transparent macOS Permissions
Every permission prompt in the UI discloses **(1) why we ask**, **(2) what it unlocks**, and **(3) how to turn it off later**:

| Permission | Why It Is Needed | Features Unlocked | How to Revoke |
| :--- | :--- | :--- | :--- |
| **Full Disk Access** | Required by macOS TCC to inspect protected app directories and accurate APFS metadata. | Complete Storage Map & Deep Clean scans | `System Settings → Privacy & Security → Full Disk Access` |
| **Removable Volumes** | Required by macOS TCC to access external USB/SSD/SD cards under `/Volumes`. | SD Forensics, Direct-I/O Stress Lab, Format Lab, Recovery | `System Settings → Privacy & Security → Files and Folders` |
| **Single-Use Admin Elevation** | Runs scoped privileged tools (`newfs_exfat`, `trimforce`) without loosening raw `/dev/rdisk*` permissions. | Experimental ExFAT Reformatting & TRIM | macOS Touch ID / password per action; no persistent daemon |
| **Optional Network / Keychain** | Used **only** if you add an optional BYOK Advisor API key (`⌘J`). | Remote advisor second opinions | Clear key in Advisor settings or remove from **Keychain Access** |

---

## 🧪 Formal Methods, Adversarial Hardening & Verification

Storage utilities operate one bug away from erasing a boot container or causing memory corruption during raw block I/O. Instead of scattering checks across UI handlers, FlashPulse Drive centralizes safety-critical invariants inside a pure, zero-GUI Rust crate — **[`crates/flashpulse-core`](crates/flashpulse-core)** — invoked by **`src-tauri/`** as a single source of truth.

### Key Architectural Safeguards

- **Fail-Closed APFS Boot-Container Firewall (`os_traits.rs`):** Resolves synthesized APFS volumes (`disk3` → `disk0s2` physical store) via `diskutil info -plist` (`APFSPhysicalStores`, `ParentWholeDisk`, `APFSContainerReference`). Refuses any destructive operation if boot resolution is missing, malformed, or conflicting.
- **Single-Use Approval FSM & 3× Revalidation (`approval_fsm.rs`, [`docs/format-safety.md`](docs/format-safety.md)):** Every destructive reformat requires a 60-second, single-use, scope- and UUID-bound token destroyed unconditionally before validation (`slot.take()`) plus `revalidate → authorize → revalidate → unmount → revalidate → write` ordering.
- **Scoped Privileged Elevation:** Never runs `chmod 666` on `/dev/rdisk*`. Executes privileged commands via parameterized single-use AppleScript (`on run argv`) and validated BSD nodes matching `^/dev/disk[0-9]+(s[0-9]+)?$`.
- **Zero-Alloc Path & Recovery Firewalls (`path_guard.rs`, [`docs/deletion-safety.md`](docs/deletion-safety.md)):** Blocks all 17 system roots, 14 prefixes, `..` traversal, top-level `$HOME` dirs, and `Keychains`; preserves trailing filename bytes verbatim when trashing without following leaf symlinks; pins external directory walks and recovery writes to separate `st_dev` mounts.
- **Overflow-Safe Health & Retention Math (`telemetry_math.rs`):** Guards composite health scores (`0..=100`) with `i64::saturating_mul`, prevents divide-by-zero in sweep sampling, and sanitizes `NaN`/`±Inf` in Arrhenius charge-retention modeling.
- **Crash-Safe SQLite Migration:** Legacy database imports use `rusqlite::backup::Backup`, run `PRAGMA integrity_check`, and atomically swap files only on verified success.
- **Formal Direct-I/O Buffer & Concurrency FSM (`aligned_buffer.rs`, `worker_fsm.rs`):** `AlignedBuffer` guarantees identical allocator `Layout` invariants across threads and zero-size safety (`PageAlignedMarker`); `WorkerCoordinator` enforces monotonic state transitions under multi-threaded barriers.

### 🎓 Learn From This Repo: Formal Methods & Reusable Future-App Playbook

Beyond diagnosing storage hardware, **FlashPulse Drive doubles as a plain-language textbook and reusable blueprint** for building high-risk software you can prove safe—from shrinking your dependency footprint first (`3` runtime crates in [`crates/flashpulse-core`](crates/flashpulse-core/Cargo.toml), zero `regex`/`once_cell`/`chrono`/`walkdir`/`scopeguard` workspace-wide, zero `unsafe libc::statvfs`) to locking down cross-layer concurrency and OS seams:

- **[Secure App Playbook](docs/secure-app-playbook.md)** — Plain-language, reusable guide for applying this three-layer architecture and verification ladder across both **desktop/CLI** and **web/edge/WASM** apps.
- **[First-Principles Formal Methods Guide](docs/formal-methods-guide.md)** — Plain-English explanation of what formal methods actually do, the verification stack (`Types → Fault Tests → proptest/fuzz → Loom → Miri → Kani (incl. 2-safety) → TLA+ → cargo-mutants/cargo-deny/verify-all`), real code bugs caught, and exact mutation-testing lessons.
- **[Atomic Architecture Blueprint & Future-App Playbook](docs/atomic-architecture-blueprint.md)** — Our repeatable 7-step recipe for future projects, covering **Rule 0 ("The Quieter You Are, the More You Hear")**, 5 reusable primitives (`consume_approval_generic`, zero-alloc byte scanners, `WorkerCoordinator`, 2-safety privacy filters, OS trait seams), and securing cross-layer interactions.
- **[TLA+ Async Protocol Model (`docs/formal/`)](docs/formal/FormatProtocol.tla)** & **[`cargo-fuzz` Parser Harnesses (`fuzz/`)](fuzz/README.md)** — System-level choreography model for hot-plug media swaps & timeouts, plus libFuzzer harnesses.
- **[Copy-Pasteable Starter Kit & Checklist (`docs/templates/`)](docs/templates/README.md)** — Drop-in Rust core module template ([`starter-core-lib.rs`](docs/templates/starter-core-lib.rs)), path-gated formal CI workflow ([`starter-ci-formal.yml`](docs/templates/starter-ci-formal.yml)), local verifier ([`starter-verify-all.sh`](docs/templates/starter-verify-all.sh)), and pre-release security checklist ([`security-guardrails-checklist.md`](docs/templates/security-guardrails-checklist.md)).

### Independent Verification Matrix

Run the entire local verification gate with one command:

```bash
./scripts/verify-all.sh
```

| Verification Layer | Command | Verified Scope | Where It Runs |
| :--- | :--- | :--- | :--- |
| **Rust Format & Strict Clippy** | `cargo fmt --all -- --check` & `cargo clippy --workspace --all-targets -- -D warnings` | Zero-warning lint policy across core, Tauri backend & tests on both macOS and Linux (safe `rustix::fs::statvfs`, zero `regex`/`once_cell`/`chrono`/`walkdir`/`scopeguard`) | CI (`macos-15` + `ubuntu-latest`) + `verify-all.sh` |
| **Unit, Property & Fault-Injection Tests** | `cargo test --workspace` | **169 passing tests** (**73** in `flashpulse-core` incl. `proptest`, `sd_intel`, macOS `MockDiskRunner`, & Linux `MockLinuxDiskRunner` + **96** in `src-tauri`; 2 physical-disk tests ignored without lab hardware) | CI (`macos-15` + `ubuntu-latest`) + `verify-all.sh` |
| **Loom Exhaustive Thread Checking** | `RUSTFLAGS="--cfg loom" cargo test -p flashpulse-core --lib loom_tests` | **3 exhaustive concurrency models** probing every lock/atomic schedule on `WorkerCoordinator` and single-use `ApprovalRecord` slots | CI (`ubuntu-latest`) + `verify-all.sh` |
| **Miri Undefined Behavior Analyzer** | `cargo +nightly miri test -p flashpulse-core` | Strict provenance, `AlignedBuffer` cross-thread drop invariants, zero-UB byte carving & binary signature detection | CI (`ubuntu-latest`) + optional local |
| **Kani Bounded Model Checking** | `cargo kani -p flashpulse-core` | **26 `#[kani::proof]` harnesses** across `aligned_buffer` (2), `carving` (3), `validation` (6, incl. Time Machine byte scanner), `worker_fsm` (1), `path_guard` (4), `approval_fsm` (3), `telemetry_math` (1), `privacy` (4, incl. **3 2-safety non-interference proofs**), and `sd_intel` (2, incl. `proof_parse_hex_pair_total_and_exact` over all 65,536 byte pairs) | CI (`ubuntu-latest`, Kani `0.68.0`) + optional local |
| **Async Protocol & Parser Fuzzing** | [`docs/formal/FormatProtocol.tla`](docs/formal/FormatProtocol.tla) & [`fuzz/`](fuzz/README.md) | TLA+ hot-plug/timeout choreography model (`FormatProtocol.cfg`, `TLC` in CI) + **4** libFuzzer targets (`fuzz_validators`, `fuzz_path_guard`, `fuzz_os_topology_parsers`, `fuzz_carving_jpeg_exif`) | CI (`tla-model-check` + weekly/dispatch [`formal-deep.yml`](.github/workflows/formal-deep.yml)) |
| **Mutation Testing & Supply Chain** | `cargo mutants` & `cargo deny check` / `npm audit --omit=dev` | **0** missed mutants across `approval_fsm`, `worker_fsm`, and `privacy` (enforced on **3** core modules in `formal-deep.yml`); `deny.toml` (`rusqlite 0.44`) & `npm` show **0** known CVEs | CI (`cargo-deny` + weekly/dispatch [`formal-deep.yml`](.github/workflows/formal-deep.yml)) + `verify-all.sh` |
| **Frontend Diagnostics, Tests & Build** | `npm run check && npm test && npm run build` | `svelte-check` (**0** errors/warnings), Vitest (**10** safety/byte-format specs), Vite production bundle | CI (`ubuntu-latest`) + `verify-all.sh` |
| **Static Security & PII Hygiene Gate** | Python gate in `verify-all.sh` | Asserts **0** `chmod 666`, **0** `{@html` XSS sinks in `src/`, **0** `Command::new("git")`, **0** home-path leaks, **0** `BrowserMock` in `dist/` | `verify-all.sh` |

<details>
<summary>Optional local setup commands for Miri, Kani, TLA+, Mutants & Fuzzing</summary>

```bash
# Exhaustive Loom thread interleavings (runs cleanly on stable Rust)
RUSTFLAGS="--cfg loom" cargo test -p flashpulse-core --lib loom_tests

# Supply-chain CVE, license, and source policy
cargo deny check

# Nightly Miri (Undefined Behavior & strict provenance)
rustup toolchain install nightly --component miri
MIRIFLAGS="-Zmiri-disable-isolation" PROPTEST_CASES=16 cargo +nightly miri test -p flashpulse-core

# Kani (Bounded Model Checking — tested with kani-verifier 0.68.0)
cargo install --locked kani-verifier && cargo kani setup
cargo kani -p flashpulse-core --output-format=terse

# Mutation testing on security-critical modules (cargo install cargo-mutants)
cargo mutants -p flashpulse-core --jobs 4 --timeout 15 --exclude-re "(kani_proofs|worker_lifecycle_transitions)" \
  -f crates/flashpulse-core/src/approval_fsm.rs -f crates/flashpulse-core/src/worker_fsm.rs \
  -f crates/flashpulse-core/src/privacy.rs -f crates/flashpulse-core/src/aligned_buffer.rs -f crates/flashpulse-core/src/path_guard.rs

# Async TLA+ spec & libFuzzer targets
java -XX:+UseParallelGC -cp tla2tools.jar tlc2.TLC -config docs/formal/FormatProtocol.cfg docs/formal/FormatProtocol.tla
cargo +nightly fuzz run fuzz_validators -- -max_total_time=30
```

</details>

---

## 🛠️ Build from Source

### Prerequisites
- **macOS 13+** (Xcode Command Line Tools)
- **Node.js 22+** (`npm ci`)
- **Rust 1.100.1+** (for Universal builds, install both targets via `rustup target add aarch64-apple-darwin x86_64-apple-darwin`)

### Development & Local Packaging

```bash
# 1. Install frontend dependencies
npm ci

# 2. Browser UI development preview (mock backend)
npm run dev

# 3. Full native Tauri macOS development app
npm run tauri dev

# 4. Run full verification suite before pushing
./scripts/verify-all.sh

# 5. Build Universal macOS .app & drag-and-drop .dmg (arm64 + x86_64)
./scripts/build-dmg.sh --universal
# On Linux (generates .deb & .AppImage with SHA-256 checksums):
./scripts/build-linux.sh
```

- Pass `--skip-verify` to `./scripts/build-dmg.sh` for fast local packaging iterations after checks pass.
- Developer ID signing & notarization are automatically enabled when `APPLE_SIGNING_IDENTITY` and notarization credentials are set; otherwise `--no-sign` produces an unsigned community bundle with a verified `SHA-256` checksum.

---

<details>
<summary>🐧 Linux Support (`#[cfg(target_os = "linux")]`) — Build & Runtime Dependencies</summary>

The native Linux backend (`src-tauri/`) compiles and runs CI workspace Clippy + tests on `ubuntu-latest`, wired to `crates/flashpulse-core`:

- **Build Dependencies (Ubuntu / Debian):**
  `sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev patchelf pkg-config`
- **Recommended Runtime Utilities:**
  - `smartmontools` (`smartctl -j`) for NVMe/SATA SMART register polling
  - `exfatprogs` (`mkfs.exfat`) + `polkit` (`pkexec`) + `udisks2` (`udisksctl`) for gated Format Lab / eject
  - `libsecret-tools` (`secret-tool`) for BYOK Advisor keyring storage (`stdin`-only, zero CLI argv secrets)
  - `gvfs` (`gio trash`) or `trash-cli` (`trash-put`) + `xdg-utils` (`xdg-open`) for safe file trashing and folder reveal
- **Direct-I/O & Topology Isolation:** Uses `O_DIRECT | O_NOFOLLOW` on physical drives (falling back cleanly to `O_NOFOLLOW` + `posix_fadvise` on `tmpfs`), `lsblk -J` + `findmnt` to block LUKS/LVM/MD/Btrfs boot backing disks, and `/sys/block/mmcblk*/device/` for direct SDHCI CID/CSD inspection. See [ARCHITECTURE.md](ARCHITECTURE.md).

</details>

---

## 📄 License & Trust Documentation

Licensed under either the **[Apache License 2.0](LICENSE-APACHE)** or the **[MIT License](LICENSE-MIT)** at your option. The “FlashPulse Drive” name and brand assets are not licensed for forks to imply endorsement.

**[Open-Source Trust Center](https://rororangler.github.io/flashpulse-drive/trust/)** · **[Trust Policy](TRUST.md)** · **[Security Policy](SECURITY.md)** · **[Privacy Policy](PRIVACY.md)** · **[Support](SUPPORT.md)** · **[Architecture](ARCHITECTURE.md)** · **[Secure App Playbook](docs/secure-app-playbook.md)** · **[Formal Methods Guide](docs/formal-methods-guide.md)** · **[Starter Kit](docs/templates/README.md)** · **[Changelog](CHANGELOG.md)** · **[Contributing](CONTRIBUTING.md)**
