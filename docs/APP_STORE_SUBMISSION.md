# FlashPulse Drive submission worksheet

| Listing field | Value |
| --- | --- |
| App name | FlashPulse Drive |
| Subtitle | SSD & SD Card Speed Test |
| Keywords | storage,benchmark,flash,memory,read,write,speed,disk,folder,space,utilities |
| Category | Utilities |
| Price | Free ($0.00) |
| Age rating | 4+ |
| Export compliance | ITSAppUsesNonExemptEncryption = false |
| Privacy nutrition label | Data Not Collected |
| Privacy URL | https://rororangler.github.io/flashpulse-drive/trust/#privacy |
| Support URL | https://rororangler.github.io/flashpulse-drive/trust/#support |

## Promotional text

Measure local read and write speeds in one tap. Compare transfer sizes and explore storage usage with an offline lab on your device.

## macOS description

Benchmark your Mac’s local storage using temporary files in App Sandbox Storage. Compare read and write throughput across transfer sizes and use Storage Map to see which accessible folders take up space. Results stay on your Mac.

## iOS and iPadOS description

Measure storage speed on your iPhone or iPad. Run a quick test or compare chunk sizes inside the app’s own storage, then explore accessible files by size. No account, network connection or external drive is required.

## Apple reviewer notes

Launch offline. Select App Sandbox Storage, tap 1-Click Speed Test and wait for the results. Open Fast Silicon Chunk Sweep and run a small probe. Both operations use temporary files. The advisor runs locally. Exhaustive formatting, raw SMART access, snapshot deletion and provider credentials are unavailable in the Store editions.

## Release verification

Build the Mac edition with `npx tauri build --config src-tauri/tauri.mas.conf.json`. Use App Store distribution signing. Inspect the archived binary, provisioning and signed entitlements, verify the public support and privacy anchors, and repeat the reviewer steps on real devices before submission.
