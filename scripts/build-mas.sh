#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
source scripts/apple-signing.sh
export DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer
case "$#" in
  0) CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}" npx tauri build --config src-tauri/tauri.mas.conf.json --bundles app --no-sign ;;
  1) [[ $1 == --skip-build ]] || exit 2 ;;
  *) exit 2 ;;
esac
APP="target/release/bundle/macos/FlashPulse Drive.app"
out=target/release/bundle/mas
MAS_APP="$out/FlashPulse Drive.app"
pkg="$out/FlashPulse Drive_2026.12.0_mas.pkg"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
nm -u "$APP/Contents/MacOS/flashpulse-drive" > "$tmp/symbols"
if grep -E 'CGSSetWindowBackgroundBlurRadius|NSPrivate' "$tmp/symbols"; then
  echo 'Private symbol found' >&2
  exit 1
fi
selected=$(profile mac "${APPLE_MAS_PROFILE:-}")
security cms -D -i "$selected" > "$tmp/profile"
DIST_ID=${APPLE_DISTRIBUTION_IDENTITY:-$(distribution_identity "$tmp/profile")}
INSTALLER_ID=${APPLE_INSTALLER_IDENTITY:-$(identity basic '"(3rd Party Mac Developer Installer|Mac Installer Distribution):')}
mkdir -p "$out"
rm -rf "$MAS_APP"
ditto "$APP" "$MAS_APP"
plist="$MAS_APP/Contents/Info.plist"
# Tauri can also merge the neighboring Direct edition Info.plist.
if /usr/libexec/PlistBuddy -c 'Print :NSSystemAdministrationUsageDescription' "$plist" >/dev/null 2>&1; then
  plutil -remove NSSystemAdministrationUsageDescription "$plist"
fi
plutil -replace CFBundleVersion -string "${MAS_BUILD_NUMBER:-1}" "$plist"
plutil -replace ITSAppUsesNonExemptEncryption -bool false "$plist"
plutil -replace LSApplicationCategoryType -string public.app-category.utilities "$plist"
cp "$selected" "$MAS_APP/Contents/embedded.provisionprofile"
chmod 644 "$MAS_APP/Contents/embedded.provisionprofile"
chmod -R a+rX "$MAS_APP"
sign=(codesign --force --sign "$DIST_ID" --options runtime --timestamp)
find "$MAS_APP/Contents" -depth \( -type f -o -type d \) -print0 > "$tmp/nested"
while IFS= read -r -d '' item; do
  case "$item" in
    "$MAS_APP/Contents/MacOS/flashpulse-drive") continue ;;
    *.framework|*.app|*.appex|*.xpc) ;;
    *) [[ -f "$item" && $(file -b "$item") == *Mach-O* ]] || continue ;;
  esac
  "${sign[@]}" "$item"
done < "$tmp/nested"
"${sign[@]}" --entitlements src-tauri/entitlements.mas.plist "$MAS_APP"
codesign --verify --deep --strict "$MAS_APP"
codesign -d --entitlements :- "$MAS_APP" > "$tmp/entitlements"
[[ $(plutil -extract 'com\.apple\.security\.app-sandbox' raw "$tmp/entitlements") == true ]]
productbuild --component "$MAS_APP" /Applications --sign "$INSTALLER_ID" "$pkg"
pkgutil --check-signature "$pkg"
du -h "$pkg"
shasum -a 256 "$pkg"
