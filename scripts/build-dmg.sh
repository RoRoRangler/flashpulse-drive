#!/usr/bin/env bash
# ==============================================================================
# FlashPulse Drive - Drag-and-Drop macOS DMG Packager (`scripts/build-dmg.sh`)
# ==============================================================================
# Builds a distributable macOS `.app` and drag-and-drop `.dmg` installer:
#   1. Runs `./scripts/verify-all.sh` (unless `--skip-verify` is passed)
#   2. Runs `npx tauri build --bundles app,dmg`
#      - Automatically passes `--no-sign` when `APPLE_SIGNING_IDENTITY` is unset
#      - Signs with `APPLE_SIGNING_IDENTITY` when configured
#   3. Optionally notarizes, staples, and assesses each DMG with APPLE_NOTARY_PROFILE
#   4. Prints the generated `.dmg` path, size, and SHA-256 checksum
# ==============================================================================

set -euo pipefail

RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

SKIP_VERIFY=false
TARGET="${TAURI_TARGET:-}"
if [[ "${UNIVERSAL:-false}" == true ]]; then TARGET=universal-apple-darwin; fi

usage() {
  cat <<'EOF'
Usage: ./scripts/build-dmg.sh [OPTIONS]

Options:
  --target TRIPLE  Build for the specified Tauri target (default: TAURI_TARGET)
  --universal      Build both macOS architectures (equivalent to UNIVERSAL=true)
  --skip-verify    Skip running ./scripts/verify-all.sh before bundling
  -h, --help       Show this help message and exit

Environment:
  APPLE_SIGNING_IDENTITY   Optional Developer ID Application certificate name.
                           When unset or empty, builds with `--no-sign`.
  ASC_KEY_ID, ASC_ISSUER_ID  App Store Connect credentials for DMG notarization.
  ASC_KEY_PATH             Optional private key location.
  APPLE_NOTARY_PROFILE     Optional notarytool Keychain profile for Developer ID builds.
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --target)
      [[ -n "${2:-}" && "$2" != -* ]] || { usage >&2; exit 2; }
      TARGET="$2"
      shift 2
      ;;
    --universal) TARGET=universal-apple-darwin; shift ;;
    --skip-verify)
      SKIP_VERIFY=true
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      echo -e "${RED}[ERROR] Unknown option: $1${NC}" >&2
      usage >&2
      exit 1
      ;;
  esac
done

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"

if [[ "$(uname -s)" != "Darwin" ]]; then
  echo -e "${RED}[ERROR] macOS (Darwin) is required to package a .app and .dmg.${NC}" >&2
  exit 1
fi

echo -e "${BLUE}==============================================================================${NC}"
echo -e "${BLUE} FlashPulse Drive - Drag-and-Drop DMG Build                                   ${NC}"
echo -e "${BLUE}==============================================================================${NC}"

if [[ "$SKIP_VERIFY" == "true" ]]; then
  echo -e "${YELLOW}[SKIPPED] Skipping ./scripts/verify-all.sh (--skip-verify passed)${NC}"
else
  echo -e "\n${BLUE}==> Running verification suite (./scripts/verify-all.sh)...${NC}"
  ./scripts/verify-all.sh
fi

BUILD_ARGS=(tauri build --bundles app,dmg)

if [[ -n "$TARGET" ]]; then BUILD_ARGS+=(--target "$TARGET"); fi

NOTARIZE=false
if [[ "${APPLE_SIGNING_IDENTITY:-}" == "Apple Development:"* ]]; then
  echo "Warning: macOS Gatekeeper and notarytool require a Developer ID Application certificate for public distribution outside the Mac App Store. Skipping notarization." >&2
elif [[ -n "${APPLE_SIGNING_IDENTITY:-}" && ( -n "${APPLE_NOTARY_PROFILE:-}" || ( -n "${ASC_KEY_ID:-}" && -n "${ASC_ISSUER_ID:-}" ) ) ]]; then
  NOTARIZE=true
fi

if [[ -n "${APPLE_SIGNING_IDENTITY:-}" ]]; then
  echo -e "\n${BLUE}==> Building signed .app and .dmg bundle (APPLE_SIGNING_IDENTITY configured)...${NC}"
else
  echo -e "\n${YELLOW}==> APPLE_SIGNING_IDENTITY is unset; building unsigned community bundle (--no-sign)...${NC}"
  BUILD_ARGS+=(--no-sign)
fi

npx "${BUILD_ARGS[@]}"

DMG_DIR=""
for dir in {target,src-tauri/target}/${TARGET:+"$TARGET/"}release/bundle/dmg {target,src-tauri/target}/release/bundle/dmg; do
  if compgen -G "$dir/*.dmg" >/dev/null; then
    DMG_DIR="$REPO_ROOT/$dir"
    break
  fi
done
if [[ -z "$DMG_DIR" ]]; then
  echo "No DMG found for target ${TARGET:-host}" >&2
  exit 1
fi

echo -e "\n${BLUE}==============================================================================${NC}"
echo -e "${GREEN} DMG Bundles Generated                                                        ${NC}"
echo -e "${BLUE}==============================================================================${NC}"

for dmg_path in "$DMG_DIR"/*.dmg; do
  [[ -f "$dmg_path" ]] || continue
  if [[ "$NOTARIZE" == true ]]; then
    if [[ -n "${ASC_KEY_ID:-}" && -n "${ASC_ISSUER_ID:-}" ]]; then
      ASC_KEY_PATH="${ASC_KEY_PATH:-$HOME/.appstoreconnect/private_keys/AuthKey_${ASC_KEY_ID}.p8}"
      xcrun notarytool submit "$dmg_path" --key "$ASC_KEY_PATH" --key-id "$ASC_KEY_ID" --issuer "$ASC_ISSUER_ID" --wait
    else
      xcrun notarytool submit "$dmg_path" --keychain-profile "$APPLE_NOTARY_PROFILE" --wait
    fi
    xcrun stapler staple "$dmg_path"
    spctl -a -vvv -t install "$dmg_path"
  fi

  rel_path="${dmg_path#"$REPO_ROOT/"}"
  size_bytes="$(stat -f%z "$dmg_path")"
  size_human="$(du -sh "$dmg_path" | awk '{print $1}')"
  checksum="$(shasum -a 256 "$dmg_path" | awk '{print $1}')"

  echo "Artifact : $rel_path"
  echo "Abs Path : $dmg_path"
  echo "Size     : $size_human ($size_bytes bytes)"
  echo "SHA-256  : $checksum"
  echo ""
done

echo "Ready to attach the .dmg and SHA-256 checksum to a GitHub Release."
