# FlashPulse Drive — Help & User Manual

Welcome to **FlashPulse Drive**, a high-integrity macOS storage analyzer, flash-health companion, and direct-I/O diagnostics lab designed for power users, storage engineers, and macOS administrators.

---

## Table of Contents
1. [Quick Start (3 Steps)](#quick-start-3-steps)
2. [Drag-and-Drop Installation](#drag-and-drop-installation)
3. [Using the Native macOS Help Menu](#using-the-native-macos-help-menu)
4. [Core Features](#core-features)
5. [Privacy & Offline-First Architecture](#privacy--offline-first-architecture)
6. [Inspecting Advisor Telemetry (Sent & Received)](#inspecting-advisor-telemetry-sent--received)
7. [Permissions Transparency Table](#permissions-transparency-table)
8. [Diagnostics & I/O Labs](#diagnostics--io-labs)
9. [Frequently Asked Questions](#frequently-asked-questions)

---

## Quick Start (3 Steps)

1. **Launch & Benchmark**: Open **FlashPulse Drive** from **Applications** to land on the Blackmagic-style Overview — click once to test your drive's real read/write speed or check your readiness badges.
2. **Pick One of Four Plain-Language Cards**:
   - **Storage Map (`⌘3`)** — see what is taking up space on your drive.
   - **Drive Health (`⌘2`)** — check SSD wear, temperature, and SD card authenticity.
   - **Deep Clean (`⌘4`)** — safely clear caches, duplicates, and Time Machine local snapshots.
   - **File Recovery (`⌘5`)** — scan and recover lost files with cross-volume protection.
3. **Go Deeper Only When Needed**: Plug in an external USB drive or SD card to unlock Direct-I/O `F_NOCACHE` stress testing, counterfeit capacity verification, and the ExFAT Cluster Sweep Lab.

---

## Drag-and-Drop Installation

1. Download the latest `FlashPulse Drive_<version>_aarch64.dmg` (Apple Silicon) or `universal.dmg` from **[GitHub Releases](https://github.com/RoRoRangler/flashpulse-drive/releases)**.
2. Double-click the `.dmg` file and drag **FlashPulse Drive** into your **Applications** folder.
3. Open **FlashPulse Drive** from **Applications**.

> **macOS Gatekeeper Note:** Developer ID signed and notarized releases open right away without any prompt. If you are testing an unsigned community or local build and macOS shows an "unidentified developer" warning, **right-click (or Control-click) → Open** the first time, or run `xattr -dr com.apple.quarantine "/Applications/FlashPulse Drive.app"` in Terminal.

---

## Using the Native macOS Help Menu

You can jump straight to guidance and audit tools from the macOS menu bar at any time:

- **Help → Start Here**: Opens the in-app Quick Start & plain-English guide explaining the Overview cards, shortcuts (`⌘1`–`⌘5`, `⌘J`), and safe workflow order.
- **Help → Security & Verification**: Opens the in-app Security & Permissions Audit modal detailing why every permission is requested, what feature it unlocks, and how to revoke it.
- **Help → Inspect Advisor Telemetry Log**: Opens the **Live Advisor Telemetry Inspector** so you can inspect the exact Sent & Received JSON for any optional BYOK Advisor call.

---

## Core Features

- **Instant SQLite-Cached Storage Map**: Rapidly scans volume hierarchies and visualizes space distribution with high-performance caching.
- **Silicon Health & SD Card Forensics**: Inspects NVMe / SSD SMART telemetry, wear leveling indices, and removable flash media integrity.
- **Direct-I/O `F_NOCACHE` Stress & Cluster Sweep Lab**: Benchmarks raw storage throughput bypassing kernel page caches using aligned memory buffers.
- **Forensic File Recovery**: Carves deleted or lost files with rigorous cross-volume `st_dev` safety checks preventing boundary bleeding.

---

## Privacy & Offline-First Architecture

FlashPulse Drive is **100% offline-first by default**. All storage analysis, silicon telemetry inspection, and cache computations run entirely locally on your Mac.

### Optional BYOK (Bring Your Own Key) Cloud Advisor
If you choose to enable AI-powered storage insights, FlashPulse Drive supports BYOK connectivity with:
- **TypeSafe JEV** (`api.typesafe.ai`)
- **SubQ** (`subq.ai`)
- **Cloudflare Clef**
- Any custom HTTPS endpoint

TypeSafe JEV is an independent third-party service with no affiliation to the FlashPulse Drive author. It is one of several equal options and is never contacted unless you add a key.

**Security Guarantees**:
- API keys are stored **exclusively in the native macOS Keychain**. They are never written to SQLite databases or config files.
- Volume names and personal paths are automatically redacted prior to any optional advisor payload transmission.

---

## Inspecting Advisor Telemetry (Sent & Received)

Whenever you use the optional **Decision Advisor** (`⌘J`), you can inspect every byte exchanged with your chosen HTTPS endpoint:

1. Open **Decision Advisor** (`⌘J`) and expand the **Live Telemetry Inspector**, or click **Help → Inspect Advisor Telemetry Log** in the macOS menu bar.
2. Review the verbatim **Sent** request JSON and **Received** response JSON side by side.
3. Verify that **`volume_name`** and personal home paths are redacted before leaving your Mac.
4. Verify that **zero API keys** or `Authorization` headers ever appear in the telemetry log.
5. Click **Copy** to export the sanitized exchange or **Clear** to wipe the in-session inspector log anytime.

---

## Permissions Transparency Table

To deliver native macOS performance and low-level storage telemetry, FlashPulse Drive may request specific system permissions. Here is exactly what we ask for, why, and how to revoke access:

| Permission | Why We Ask | Features Unlocked | How to Turn Off / Revoke |
| :--- | :--- | :--- | :--- |
| **Full Disk Access** | Required to read directory listings and file metadata across protected APFS volumes and user home folders. | Instant Storage Map & Space Analyzer | System Settings > Privacy & Security > Full Disk Access > Toggle off FlashPulse Drive. |
| **Single-Use Admin Elevation** | Required for low-level utility operations such as **Experimental** `newfs_exfat` reformatting (removable drives only, triple confirmation required) or trim execution (`trimforce`). | Storage Formatting & Trim Lab | Prompt requires explicit biometric or password confirmation per action; no standing root daemon. |
| **Removable Volumes** | Required to detect, mount, and probe external USB drives and SD card readers. | SD Card Forensics & External Lab | Revoke file/folder access prompts in macOS Privacy settings or disconnect drives. |
| **Optional Network / Keychain** | Required only if you configure an optional BYOK cloud AI advisor. | Cloud Storage Recommendations | Disable AI Advisor in app settings and delete key from macOS Keychain. |

---

## Diagnostics & I/O Labs

- **Cluster Sweep**: Tests sector response times across custom block sizes. **Fast Silicon Sweep** is non-destructive by default. Physical `newfs_exfat` partition reformatting is **Experimental**, is available only on removable drives, and erases all data on the target after triple confirmation.
- **Direct-I/O Benchmark**: Bypasses the OS page cache to measure true physical drive latency and burst transfer rates.

---

## Frequently Asked Questions

**Q: Can FlashPulse Drive damage my data?**  
A: Read-only analysis and caching operations are entirely non-destructive. Destructive labs (such as reformatting) require explicit user consent and single-use administrative authorization.

**Q: Where can I report bugs or request features?**  
A: Visit our [GitHub Repository](https://github.com/RoRoRangler/flashpulse-drive) to open issues or pull requests.
