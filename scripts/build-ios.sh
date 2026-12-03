#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
source scripts/apple-signing.sh
export DEVELOPER_DIR="${DEVELOPER_DIR:-/Applications/Xcode.app/Contents/Developer}"
export IPHONEOS_DEPLOYMENT_TARGET=16.0
mode=export
target=aarch64-apple-ios
destination='generic/platform=iOS'
for arg in "$@"; do
  case "$arg" in
    --simulator) mode=simulator ;;
    --no-export) [[ $mode == simulator ]] || mode=archive ;;
    *) exit 2 ;;
  esac
done
if [[ $mode == simulator ]]; then
  destination='generic/platform=iOS Simulator'
  if [[ $(uname -m) == arm64 ]]; then target=aarch64-apple-ios-sim; else target=x86_64-apple-ios; fi
fi
npm run build
# Use the compiler that owns the installed iOS standard library.
export PATH="$(dirname "$(rustup which rustc)"):$PATH"
CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}" cargo rustc --locked -p flashpulse-drive --lib --crate-type staticlib --target "$target" --release --no-default-features --features tauri/custom-protocol
project=src-tauri/gen/apple
(cd "$project" && xcodegen generate)
out="$PWD/target/release/bundle/ios"
mkdir -p "$out"
name='FlashPulse Drive'
archive="$out/$name.xcarchive"
build=(xcodebuild -project "$project/$name.xcodeproj" -scheme "$name" -configuration Release -destination "$destination" -derivedDataPath "$out/DerivedData" "RUST_TARGET=$target" "CURRENT_PROJECT_VERSION=${IOS_BUILD_NUMBER:-1}")
if [[ $mode == simulator ]]; then
  "${build[@]}" build CODE_SIGN_STYLE=Automatic "ARCHS=$(uname -m)"
  exit
fi
if [[ $mode == archive ]]; then
  if [[ -n ${DEVELOPMENT_TEAM:-} ]]; then
    signing=(CODE_SIGN_STYLE=Automatic "DEVELOPMENT_TEAM=$DEVELOPMENT_TEAM")
  else
    signing=(CODE_SIGNING_ALLOWED=NO CODE_SIGN_IDENTITY="")
  fi
  "${build[@]}" archive -archivePath "$archive" "${signing[@]}"
  exit
fi
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
selected=$(profile ios "${APPLE_IOS_PROFILE:-}")
security cms -D -i "$selected" > "$tmp/profile"
team=$(plutil -extract TeamIdentifier.0 raw "$tmp/profile")
uuid=$(plutil -extract UUID raw "$tmp/profile")
dist=${APPLE_DISTRIBUTION_IDENTITY:-$(distribution_identity "$tmp/profile")}
"${build[@]}" archive -archivePath "$archive" CODE_SIGN_STYLE=Manual "DEVELOPMENT_TEAM=$team" "CODE_SIGN_IDENTITY=$dist" "PROVISIONING_PROFILE_SPECIFIER=$uuid"
python3 - "$tmp/export.plist" "$team" "$uuid" "$dist" <<'PY'
import plistlib,sys
path,team,profile,identity=sys.argv[1:]
with open(path,'wb') as f:
    plistlib.dump(dict(method='app-store-connect',signingStyle='manual',teamID=team,signingCertificate=identity,manageAppVersionAndBuildNumber=False,provisioningProfiles={'app.flashpulse.drive':profile}),f)
PY
xcodebuild -exportArchive -archivePath "$archive" -exportOptionsPlist "$tmp/export.plist" -exportPath "$tmp/export"
mv "$tmp/export/$name.ipa" "$out/$name.ipa"
shasum -a 256 "$out/$name.ipa"
