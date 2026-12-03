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

    subgraph IPC ["Tauri v2 IPC & macOS Host Adapters (src-tauri/)"]
        TauriCmd["Audited Tauri Commands\n(commands/, security.rs, jev.rs, hygiene.rs)"]
        IOKit["macOS IOKit / diskutil -plist / F_NOCACHE"]
        Keychain["macOS Keychain (security -i)"]
    end

    subgraph Core ["Pure-Rust Single Source of Truth (crates/flashpulse-core)"]
        Validation["validation.rs\n(BSD, SSRF, Key, TM, APFS, Label)"]
        DiskRunner["os_traits.rs\n(DiskCommandRunner Trait & Firewall)"]
        AlignedBuf["aligned_buffer.rs\n(4096-byte Direct-I/O Buffer)"]
        Carver["carving.rs\n(CRC7, EXIF, JPEG Carving, Patterns)"]
        WorkerFSM["worker_fsm.rs\n(WorkerCoordinator & ThermalAction)"]
    end

    SvelteUI --> TabBoundary
    SvelteUI --> PermUI
    TabBoundary --> TauriCmd
    TauriCmd --> Validation
    TauriCmd --> DiskRunner
    TauriCmd --> AlignedBuf
    TauriCmd --> Carver
    TauriCmd --> WorkerFSM
    DiskRunner --> IOKit
    TauriCmd --> Keychain
```

---

## Crate & Directory Breakdown

### 1. `crates/flashpulse-core` (Pure-Rust Core & Single Source of Truth)
- **Zero GUI or Tauri Dependencies**: Compiles and runs deterministically on both macOS and Linux (`ubuntu-latest` in CI).
- **Modules**:
  - `validation.rs`: Regex/lexical device validators, SSRF-hardened HTTPS endpoint validation, API key header/config injection guards, Time Machine snapshot validation, ExFAT label sanitization, cluster size bounds, and APFS backing-store plist extraction.
  - `os_traits.rs`: `DiskCommandRunner` trait, `SystemDiskCommandRunner` (macOS `diskutil info -plist`), and `validate_removable_drive_with_runner` removable-drive safety firewall.
  - `aligned_buffer.rs`: 4096-byte page-aligned `AlignedBuffer` for zero-copy Direct-I/O (`F_NOCACHE` / `O_DIRECT`) with strict provenance under Miri (`PageAlignedMarker` for `size == 0`) and matching `Layout` deallocation.
  - `carving.rs`: SD CRC7 (`<= 0x7F`), deterministic flash verification payload generators/verifiers, panic-free `&[u8]` EXIF parsing, and embedded JPEG carving.
  - `worker_fsm.rs`: `WorkerCoordinator` single-writer monotonic run-ID + cancellation FSM and `evaluate_thermal_action` monotonic thermal throttle/abort logic.

### 2. `src-tauri/` (Tauri v2 IPC & macOS Native Adapters)
- **Thin Audited Bridge**: Calls directly into `flashpulse_core` so security and integrity checks cannot drift between tests and production binaries.
- **macOS Integration**: Interfaces with `diskutil`, IOKit / `smartctl -j`, `fcntl(F_NOCACHE)`, `newfs_exfat` via single-use scoped `osascript`, `tmutil`, and macOS Keychain (`security -i` stdin + `0600` temporary `curl -K` config files).

### 3. `src/` (Svelte 5 Frontend)
- **Svelte 5 Runes**: Built with `$state`, `$derived`, `$effect`, and `$props`, zero `{@html` XSS sinks, and semantic accessible HTML.
- **Resilience & Transparency**: Major views are isolated with `TabBoundary.svelte`, and system permissions are documented inline via `src/lib/ui/PermissionExplainer.svelte`.

---

## Single-Source-of-Truth Verification Table

Every safety-critical primitive in `src-tauri/` delegates directly to a verified implementation in `crates/flashpulse-core`:

| `src-tauri/` Module | Proven `crates/flashpulse-core` Symbol(s) | Invariant Enforced | Verification Coverage |
| :--- | :--- | :--- | :--- |
| `src-tauri/src/security.rs` | `validation::{validate_bsd_device, validate_bsd_partition}` | Strict `/dev/disk[0-9]+(s[0-9]+)?` / partition pattern; blocks `disk0`, `disk0*` (including leading-zero variants), traversal, and shell metacharacters | `2 #[cfg(kani)]` proofs, `proptest`, unit tests |
| `src-tauri/src/jev.rs` | `validation::{validate_api_key, validate_https_endpoint}` | Rejects CR/LF/NUL/quote header & `curl -K` config injections; enforces `https://` and blocks localhost/private/link-local SSRF IPs | `proptest` (arbitrary input & SSRF prefix fuzzing), unit tests |
| `src-tauri/src/hygiene.rs` | `validation::validate_tm_snapshot_name` | Enforces strict Time Machine snapshot timestamp grammar before invoking `tmutil` | Unit tests |
| `src-tauri/src/commands/util.rs` | `aligned_buffer::AlignedBuffer` | Base pointer always 4096-byte aligned; `size == 0` uses aligned `NonNull::dangling()` without allocator UB; safe cross-thread `Drop` | `2 #[cfg(kani)]` proofs, `proptest`, CI `Miri` |
| `src-tauri/src/commands/recovery.rs` | `carving::carve_embedded_jpeg` | Panic-free `&[u8]` byte-slice carving; returned slice always starts with `0xFF 0xD8` and ends with `0xFF 0xD9` | `2 #[cfg(kani)]` proofs, `proptest`, CI `Miri` |
| `src-tauri/src/commands/sd_card.rs` | `carving::compute_crc7` | Panic-free SD Specification 7-bit CRC strictly `<= 0x7F` | `proptest`, unit tests |
| `src-tauri/src/commands/stress_test.rs` | `worker_fsm::{WorkerCoordinator, evaluate_thermal_action, ThermalAction}` | Single active writer run; stale workers cannot clobber newer runs; thermal action is monotonic and aborts on non-finite (`NaN`/`Inf`) temperatures | Multithreaded barrier tests (25x interleaving), `proptest`, unit tests |
| `src-tauri/src/commands/format_lab.rs` *(firewall parity & staged trait seam)* | `os_traits::{DiskCommandRunner, validate_removable_drive_with_runner}`, `validation::{extract_apfs_backing_whole_disks_from_dict, sanitize_volume_label, validate_cluster_size_kb}` | Blocks boot/root APFS backing physical disks & containers; requires `/Volumes/<name>` lexical mount; clamps ExFAT cluster sizes (`16..=4096` KB power-of-two) and labels (`1..=11` ASCII `[A-Z0-9_-]`) | `7 MockDiskRunner` fault-injection tests, `proptest`, unit tests |

---

## Linux Portability Blueprint

Approximately **75–80% of FlashPulse Drive** (`crates/flashpulse-core`, Tauri v2, Svelte 5, `rusqlite`, `jwalk`/`rayon`, `sysinfo`) is already OS-portable. Enabling a native Linux port requires implementing OS-gated adapters (`#[cfg(target_os = "linux")]`) without touching core domain logic:

1. **Block Topology & Firewall (`LinuxDiskCommandRunner`)**:
   - Implement `flashpulse_core::os_traits::DiskCommandRunner` (or a Linux-typed sibling adapter in `os_traits.rs`) backed by `lsblk -J -b -O` / `udisksctl` instead of `diskutil info -plist`.
   - Map boot-root backing device traversal (`findmnt -n -o SOURCE /` + LVM/cryptsetup/MD parent resolution) to the same whole-disk exclusion set used by `validate_removable_drive_with_runner`.
2. **Direct-I/O Stress Lab**:
   - Replace `fcntl(fd, F_NOCACHE, 1)` with `open(..., O_DIRECT)` using the exact same 4096-byte page-aligned `flashpulse_core::AlignedBuffer`.
3. **Formatting & Privilege Elevation**:
   - Replace `newfs_exfat` with `mkfs.exfat` (`exfatprogs`) and single-use `osascript` elevation with `pkexec` / polkit.
4. **BYOK Secret Storage**:
   - Replace macOS Keychain (`security -i`) with `libsecret` (`secret-service` / `oo7`) while retaining `validate_api_key`, `validate_https_endpoint`, and `0600` temporary `curl -K` configs.
5. **Hardware & SMART Telemetry**:
   - Replace `ioreg` / `system_profiler` probes with `/sys/block/*/device/*` + `udevadm info`, while reusing the existing `smartctl -j` JSON parser identically.

## Store edition contract

Rust reports edition capabilities through one Tauri command. Svelte shares the result through a store and disables privileged controls while detection is pending. Native command handlers independently enforce the restrictions. The sandbox scanner creates a dedicated Storage directory under app data, measures its filesystem using statvfs, and registers that exact directory for temporary benchmark files. Fast sweeps cannot apply a format.

The Direct build enables the custom-window Cargo feature by default. The MAS configuration replaces the window definition and selects a Cargo runner that disables default features. Use the submission worksheet for build and signed-device acceptance steps.
