# FlashPulse Drive Support

## Quick Start

Select App Sandbox Storage and tap 1-Click Speed Test. Keep the app open until read and write speeds appear. Choose Fast Silicon Chunk Sweep to compare transfer sizes using temporary files. Open Storage Map to inspect accessible files.

## Troubleshooting

If a write fails, check available space and retry on a writable target. For an interrupted test, reopen the app and run it again. Store editions use local analysis and cannot delete Time Machine snapshots or reformat disks.

## Compare editions

| Capability | Mac App Store | iOS / iPadOS App Store | Direct notarized .dmg Pro Lab |
| --- | --- | --- | --- |
| Speed test and Fast Silicon Chunk Sweep | App Sandbox Storage | App Sandbox Storage | Local speed test and removable-drive sweep |
| Storage map | Accessible folders | Accessible folders | Accessible folders and volumes |
| Raw SMART telemetry | No | No | Compatible drives |
| Exhaustive Multi-Reformat | No | No | Eligible removable media |
| Time Machine snapshot management | No | No | Local snapshots |
| Advisor | Local only | Local only | Local or optional HTTPS provider |

## Revoking permissions

On macOS, review Files and Folders and Full Disk Access in System Settings → Privacy & Security. For Direct BYOK, remove the saved key in the advisor and revoke it with the provider. On iOS, deleting the app removes its local container.

[Open a support issue](https://github.com/RoRoRangler/flashpulse-drive/issues). Include your edition, OS version and steps. Omit private paths, keys and disk contents.
