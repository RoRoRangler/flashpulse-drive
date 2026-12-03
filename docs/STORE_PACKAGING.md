# Store packaging

Both editions use the existing bundle identifier and marketing version. The macOS script stages a separate copy, inspects undefined symbols, embeds the profile, signs nested code before the app, verifies sandbox entitlements and checks the installer signature. Run `scripts/build-mas.sh`. Use `--skip-build` to package an existing release bundle.

The iOS project links a Rust static library containing the compiled frontend. XcodeGen owns the native project. Run `scripts/build-ios.sh --simulator` for the host simulator architecture, `--no-export` for an automatically signed device archive, or omit flags for manual Store distribution. Install the corresponding Rust target through rustup. Automatic device signing may require DEVELOPMENT_TEAM. Use MAS_BUILD_NUMBER or IOS_BUILD_NUMBER consistently for packaging and upload.

## Release tasks

1. Run the repository verifier and generate both signed packages on a provisioned Mac.
2. Run the submission worksheet's reviewer steps on the signed builds.
3. Run `scripts/publish-appstore.mjs --check` with Node 22 or newer.
4. Run `--sync-metadata` to update en-US listing fields for both platforms and set a US-based free price schedule. Apple calculates the age rating from the questionnaire. Review the answers and publish the privacy declaration in App Store Connect.
5. Upload each verified package with `--upload-mac` or `--upload-ios` and its file path. Confirm processing in App Store Connect.
