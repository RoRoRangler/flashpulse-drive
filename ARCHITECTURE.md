# Architecture & System Design

FlashPulse Drive is structured around a strict separation of concerns, isolating pure storage algorithms, security validators, aligned memory abstractions, and finite-state worker coordination inside `crates/flashpulse-core` while keeping OS adapters and Tauri IPC commands in `src-tauri/` and reactive presentation in `src/`.

---

## High-Level Architecture Diagram

```mermaid
flowchart TD
    subgraph UI ["Frontend Tier (Svelte 5 + TypeScript)"]
        SvelteUI["Svelte 5 Components\n(src/lib/)"]
        TabBoundary["TabBoundary Error Isolation"]
        PermUI["PermissionExplainer\n(src/lib/ui/)"]
    end

    subgraph IPC ["Tauri v2 IPC & Native Host Adapters (src-tauri/)"]
        TauriCmd["Audited Tauri Commands\n(commands/, security.rs, jev.rs, hygiene.rs)"]
        IOKit["macOS IOKit / diskutil / F_NOCACHE\nLinux sysfs / lsblk / findmnt / O_DIRECT"]
        Keychain["macOS Keychain (security -i)\nLinux libsecret (secret-tool)"]
    end

    subgraph Core ["Pure-Rust Single Source of Truth (crates/flashpulse-core — 9 Modules)"]
        Validation["validation.rs\n(Byte-Scanned BSD/Linux, SSRF, Key, TM, APFS, Label)"]
        DiskRunner["os_traits.rs\n(macOS & Linux Topology Trait Firewalls)"]
        AlignedBuf["aligned_buffer.rs\n(4096-byte Direct-I/O Buffer)"]
        Carver["carving.rs\n(CRC7, 25+ Signatures, EXIF, JPEG Carving)"]
        WorkerFSM["worker_fsm.rs\n(WorkerCoordinator & ThermalAction)"]
        PathGuard["path_guard.rs\n(Deletion, Home, Keychain & Recovery Guards)"]
        ApprovalFSM["approval_fsm.rs\n(Generic Format Token FSM & guarded_format)"]
        TelemetryMath["telemetry_math.rs\n(Health Score, Arrhenius & Thermal Math)"]
        Privacy["privacy.rs\n(BYOK Label Redaction & Secret Scrubbing)"]
    end

    SvelteUI --> TabBoundary
    SvelteUI --> PermUI
    TabBoundary --> TauriCmd
    TauriCmd --> Validation
    TauriCmd --> DiskRunner
    TauriCmd --> AlignedBuf
    TauriCmd --> Carver
    TauriCmd --> WorkerFSM
    TauriCmd --> PathGuard
    TauriCmd --> ApprovalFSM
    TauriCmd --> TelemetryMath
    TauriCmd --> Privacy
    DiskRunner --> IOKit
    TauriCmd --> Keychain
```

---

## Crate & Directory Breakdown

### 1. `crates/flashpulse-core` (Pure-Rust Core & Single Source of Truth)
- **Zero GUI or Tauri Dependencies**: Compiles and runs deterministically on both macOS and Linux (`ubuntu-latest` in CI).
- **Modules (9 Pure-Rust Modules)**:
  - `validation.rs`: Zero-alloc byte-scanner BSD & Linux device/partition validators (`disk0*` / `loop` / `dm-*` / `md*` isolation), SSRF-hardened HTTPS endpoint validation, API key header/config injection guards, Time Machine snapshot validation, ExFAT label sanitization, cluster size bounds, and APFS backing-store plist extraction.
  - `os_traits.rs`: `DiskCommandRunner` (`macOS diskutil info -plist`) + `LinuxDiskCommandRunner` (`lsblk -J` + `findmnt`), LUKS/LVM/MD RAID/Btrfs boot-root isolation, and removable-drive safety firewalls.
  - `aligned_buffer.rs`: 4096-byte page-aligned `AlignedBuffer` for zero-copy Direct-I/O (`F_NOCACHE` / `O_DIRECT`) with strict provenance under Miri (`PageAlignedMarker` for `size == 0`) and matching `Layout` deallocation.
  - `carving.rs`: SD CRC7 (`<= 0x7F`), deterministic flash verification payload generators/verifiers, 25+ container/RAW binary signature detection (`detect_signature_from_bytes`), panic-free `&[u8]` EXIF parsing, and embedded JPEG carving.
  - `worker_fsm.rs`: `WorkerCoordinator` single-writer monotonic run-ID + cancellation FSM and `evaluate_thermal_action` monotonic thermal throttle/abort logic.
  - `path_guard.rs`: Zero-alloc deletion, recovery-destination, and flat recovery-filename safety firewall (17 protected roots, 14 prefixes, `/Users` & `/home` guards, case-insensitive `Keychains` + `.ssh`/`.gnupg`/`.local/share/keyrings` protection, plus Linux recovery prefix guards).
  - `approval_fsm.rs`: Unified generic single-use 60s TTL approval FSM (`consume_approval_generic`), `FormatRunner` 3× revalidation protocol (`guarded_format`), and bounds-safe `sample_block_index`.
  - `telemetry_math.rs`: Overflow-safe SMART composite health scoring (`0..=100`), factory dielectric fatigue bounds, saturating thermal estimation, and `NaN`/`±Inf`-sanitized Arrhenius retention math.
  - `privacy.rs`: Type-safe BYOK volume label redaction (`redact_volume_label`), recursive secret scrubbing (`sanitize_json_secrets`), and masked key preview slicing (`key_preview_plan`).

> **Educational Playbook:** See [First-Principles Formal Methods Guide](docs/formal-methods-guide.md), [Atomic Architecture Blueprint](docs/atomic-architecture-blueprint.md), and the reusable starter kit in [`docs/templates/`](docs/templates/README.md).

### 2. `src-tauri/` (Tauri v2 IPC & Native macOS / Linux Adapters)
- **Thin Audited Bridge**: Calls directly into `flashpulse_core` so security and integrity checks cannot drift between tests and production binaries.
- **macOS Integration**: Interfaces with `diskutil`, IOKit / `smartctl -j`, `fcntl(F_NOCACHE)`, `newfs_exfat` via single-use scoped `osascript`, `tmutil`, `gio`/Finder Trash, and macOS Keychain (`security -i` stdin + `0600` temporary `curl -K` config files).
- **Linux Integration**: Interfaces with `lsblk -J` + `findmnt`, `/sys/block/*` + `smartctl -j`, `O_DIRECT` (with clean `EINVAL` fallback to `O_NOFOLLOW` + `posix_fadvise`), `mkfs.exfat` (`exfatprogs`) via scoped `/usr/bin/pkexec`, `udisksctl`, `gio trash` / `trash-put`, `xdg-open`, and `libsecret` (`secret-tool` stdin).

### 3. `src/` (Svelte 5 Frontend)
- **Svelte 5 Runes**: Built with `$state`, `$derived`, `$effect`, and `$props`, zero `{@html` XSS sinks, and semantic accessible HTML.
- **Resilience & Transparency**: Major views are isolated with `TabBoundary.svelte`, and system permissions are documented inline via `src/lib/ui/PermissionExplainer.svelte`.

---

## Single-Source-of-Truth Verification Table

Every safety-critical primitive in `src-tauri/` delegates directly to a verified implementation in `crates/flashpulse-core`:

| `src-tauri/` Module | Proven `crates/flashpulse-core` Symbol(s) | Invariant Enforced | Verification Coverage |
| :--- | :--- | :--- | :--- |
| `src-tauri/src/security.rs` | `validation::{validate_bsd_device, validate_bsd_partition, validate_linux_block_device, validate_linux_partition}`, `os_traits::{SystemLinuxDiskCommandRunner, validate_linux_mount_point_with_runner}`, `path_guard::{check_raw_deletion_bytes, validate_deletion_path_policy}` | Zero-alloc byte scanners for BSD & Linux nodes (`disk0*` / `loop` / `dm-*` blocked); 17 protected roots, 14 prefixes, `$HOME` (`Keychains`, `.ssh`, `.gnupg`, `.local/share/keyrings`), & Linux mount bounds enforced | `4 #[cfg(kani)]` proofs (`path_guard`), `3 #[cfg(kani)]` (`validation`), `proptest`, unit tests |
| `src-tauri/src/commands/recovery.rs` | `carving::{carve_embedded_jpeg, detect_signature_from_bytes, parse_jpeg_exif_bytes}`, `path_guard::{validate_recovery_dest_policy, sanitize_recovery_filename}` | Panic-free `&[u8]` byte-slice carving (`0xFF 0xD8..0xFF 0xD9`) & 25+ signature detection; macOS & Linux system recovery destinations blocked; output filenames strictly flat | `3 #[cfg(kani)]` proofs (`carving`), `1 #[cfg(kani)]` (`path_guard`), `proptest`, CI `Miri` |
| `src-tauri/src/commands/format_lab.rs` | `approval_fsm::{consume_approval_generic, consume_approval_ticket, guarded_format, sample_block_index, FormatRunner, MediaIdentity}`, `os_traits::{DiskCommandRunner, LinuxDiskCommandRunner, validate_removable_drive_with_runner, validate_linux_removable_drive_with_runner, extract_linux_media_identity_from_lsblk}`, `validation::{extract_apfs_backing_whole_disks_from_dict, sanitize_volume_label, validate_cluster_size_kb}` | Unified generic single-use 60s TTL approval token (zero model drift); 3× revalidation before write; panic-free block sampling; blocks boot/root APFS & LUKS/LVM/Btrfs backing stores; clamps ExFAT labels & cluster sizes | `5 #[cfg(kani)]` proofs (`approval_fsm`: 3, `validation`: 2), `MockDiskRunner` & `MockLinuxDiskRunner` fault-injection tests, `proptest`, unit tests |
| `src-tauri/src/jev.rs` | `validation::{validate_api_key, validate_https_endpoint}`, `privacy::{redact_volume_label, sanitize_json_secrets, format_key_preview}` | Rejects CR/LF/NUL/quote header & `curl -K` config injections; enforces `https://` & blocks SSRF IPs; redacts volume names & scrubs JSON credentials (`security -i` / `secret-tool` stdin) | `1 #[cfg(kani)]` proof (`privacy`), `proptest` (SSRF, header injection, JSON secret stripping), CI `Miri` |
| `src-tauri/src/hygiene.rs` | `validation::validate_tm_snapshot_name` | Enforces strict Time Machine snapshot timestamp grammar before invoking `tmutil` (macOS only; clean empty/error on Linux) | Unit tests |
| `src-tauri/src/commands/util.rs` | `aligned_buffer::AlignedBuffer` | Base pointer always 4096-byte aligned; `size == 0` uses aligned `NonNull::dangling()` without allocator UB; safe cross-thread `Drop`; `F_NOCACHE` (macOS) / `O_DIRECT` + `posix_fadvise` (Linux) | `2 #[cfg(kani)]` proofs, `proptest`, CI `Miri` |
| `src-tauri/src/commands/sd_card.rs` | `carving::compute_crc7`, `telemetry_math::compute_arrhenius_metrics` | Panic-free SD Specification 7-bit CRC (`<= 0x7F`); `NaN`/`±Inf`-sanitized monotonic Arrhenius retention metrics; reads IORegistry (`macOS`) & `/sys/block/mmcblk*` (`Linux`) | `proptest`, unit tests |
| `src-tauri/src/health.rs` | `telemetry_math::{calculate_health_score, calculate_factory_age_and_dielectric_at, estimate_thermal_celsius}` | Overflow-safe `0..=100` composite score (`saturating_mul`); factory calendar bounds; saturating thermal deltas; `smartctl -j` + sysfs fallback | `1 #[cfg(kani)]` proof, `4 proptest` suites, unit tests |
| `src-tauri/src/commands/stress_test.rs` | `worker_fsm::{WorkerCoordinator, evaluate_thermal_action, ThermalAction}`, `aligned_buffer::AlignedBuffer` | Single active writer run; stale workers cannot clobber newer runs; thermal action is monotonic and aborts on non-finite (`NaN`/`Inf`) temperatures; 4096-byte aligned `O_DIRECT` writes/reads | `1 #[cfg(kani)]` proof, multithreaded barrier tests (25x interleaving), `proptest`, unit tests |

---

## Linux Native Adapter Architecture (`#[cfg(target_os = "linux")]`)

Over **80% of FlashPulse Drive** (`crates/flashpulse-core`, Tauri v2, Svelte 5, `rusqlite`, `jwalk`/`rayon`, `sysinfo`) compiles identically across macOS and Linux, with OS-native Linux adapters wired behind `#[cfg(target_os = "linux")]`:

1. **Block Topology & Firewall (`LinuxDiskCommandRunner`)**:
   - Implemented in `crates/flashpulse-core::os_traits::SystemLinuxDiskCommandRunner` using `lsblk -J -b` and `findmnt -n -o SOURCE /`.
   - Resolves boot/system backing storage recursively through LUKS (`crypt`), LVM (`lvm`), MD RAID (`md`), and Btrfs subvolume brackets (`/dev/nvme0n1p2[/@]`) so sibling partitions on the OS disk are unconditionally blocked.
2. **Direct-I/O Stress Lab**:
   - Uses `O_DIRECT | O_NOFOLLOW` with the exact same 4096-byte page-aligned `flashpulse_core::AlignedBuffer` (falling back cleanly to `O_NOFOLLOW` + `posix_fadvise(POSIX_FADV_DONTNEED)` only on virtual filesystems like `tmpfs` that return `EINVAL`).
3. **Formatting & Privilege Elevation**:
   - Executes `mkfs.exfat` (`exfatprogs`) directly via `/usr/bin/pkexec` (polkit) with `udisksctl unmount`/`mount`, retaining the full `approval_fsm` 3× revalidation protocol.
4. **BYOK Secret Storage**:
   - Stores API keys in `libsecret` (`secret-tool store/lookup/clear` via stdin — zero CLI argv exposure) alongside SSRF-checked `https://` endpoints and `0600` `curl -K` configs.
5. **Hardware, SDHCI & SMART Telemetry**:
   - Parses `smartctl -j` identically across platforms, with `/sys/block/*` + `/sys/block/mmcblk*/device/{cid,csd,manfid,oemid}` + `hwmon` thermal zone fallbacks on Linux.

## Store edition contract

Rust reports edition capabilities through one Tauri command. Svelte shares the result through a store and disables privileged controls while detection is pending. Native command handlers independently enforce the restrictions. The sandbox scanner creates a dedicated Storage directory under app data, measures its filesystem using statvfs, and registers that exact directory for temporary benchmark files. Fast sweeps cannot apply a format.

The Direct build enables the custom-window Cargo feature by default. The MAS configuration replaces the window definition and selects a Cargo runner that disables default features. Use the submission worksheet for build and signed-device acceptance steps.
