# FlashPulse Drive Open-Source Trust Center

## Edition capability matrix

| Capability | Mac App Store | iOS / iPadOS App Store | Direct notarized .dmg Pro Lab |
| --- | --- | --- | --- |
| Speed test and Fast Silicon Chunk Sweep | App Sandbox Storage | App Sandbox Storage | Local speed test and removable-drive sweep |
| Storage map | Accessible folders | Accessible folders | Accessible folders and volumes |
| Raw SMART telemetry | No | No | Compatible drives |
| Exhaustive Multi-Reformat | No | No | Eligible removable media |
| Time Machine snapshot management | No | No | Local snapshots |
| Advisor | Local only | Local only | Local or optional HTTPS provider |

## Five safety locks

1. Store editions restrict sweeps to files inside App Sandbox Storage.
2. The format validator checks the target against the boot drive and its APFS backing devices.
3. Destructive operations validate the BSD partition identifier and removable mount before formatting.
4. Fast Silicon Chunk Sweep measures temporary files. Exhaustive Multi-Reformat requires explicit selection and confirmation.
5. Benchmark files use unique names and exclusive creation to protect existing files.

## Permissions transparency

| Access | Purpose | User control |
| --- | --- | --- |
| App container | Probe files and local results | Use App Sandbox Storage without granting another folder |
| Selected folders and removable media | Read file sizes or write benchmark probes | Choose only the directory you want to inspect |
| Full Disk Access (Direct Mac) | Inspect protected folders | Revoke in System Settings → Privacy & Security |
| Administrator approval (Direct Mac) | Selected privileged disk operations | Cancel the system prompt |
| Login Keychain and outbound HTTPS (Direct Mac) | Optional provider credentials and requested evaluations | Remove the key in the advisor and revoke it with the provider |

## Formal verification

Run `./scripts/verify-all.sh` for formatting, Clippy, Rust tests including proptest, frontend checks and source hygiene. Miri checks exercised memory operations in flashpulse-core. Kani checks bounded proof harnesses there. The script reports optional tools as skipped when unavailable. These checks cover specific invariants and test cases.

## Signing and checksum verification

For a Direct release, compare `shasum -a 256 FlashPulse.dmg` with the SHA-256 published for that exact artifact. Substitute the downloaded filename. Run `xcrun stapler validate FlashPulse.dmg` and `spctl -a -vvv -t install FlashPulse.dmg` to inspect the notarization ticket and Gatekeeper assessment.

[Report a vulnerability privately](https://github.com/RoRoRangler/flashpulse-drive/security/advisories/new).
