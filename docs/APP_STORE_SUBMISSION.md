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

## Screenshots and submission readiness

Place the final en-US PNGs under `screenshots/macos/`, `screenshots/iphone/` (6.7-inch), and `screenshots/ipad/` (12.9-inch third generation). Name them in display order, for example `01-overview.png`. Use one to ten images per directory.

Run `node scripts/publish-appstore.mjs --doctor` to check local inputs, registration, distribution signing records and localized version metadata. Set `ASC_SCREENSHOTS_DIR` to check another directory. Run `node scripts/publish-appstore.mjs --upload-screenshots screenshots` after creating the app, target versions and en-US listings. The uploader reserves each asset, sends its parts and verifies Apple's processing state and source checksum. If a previous reservation is incomplete or a filename has changed contents, inspect that asset in App Store Connect before retrying.

Before submission, inspect the packaged macOS Info.plist for the absence of NSSystemAdministrationUsageDescription. Exercise the sandbox menus and permission panels on-device and review the processed screenshots in each listing.
