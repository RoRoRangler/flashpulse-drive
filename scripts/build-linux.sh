#!/usr/bin/env bash
# ==============================================================================
# FlashPulse Drive - Linux .deb & .AppImage Packager (`scripts/build-linux.sh`)
# ==============================================================================
# Builds distributable Linux `.deb` and `.AppImage` bundles:
#   1. Runs `./scripts/verify-all.sh` (unless `--skip-verify` is passed)
#   2. Runs `APPIMAGE_EXTRACT_AND_RUN=1 npx tauri build --bundles deb,appimage`
#   3. Prints each generated package path, size, and SHA-256 checksum
# ==============================================================================

set -euo pipefail

RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

SKIP_VERIFY=false
TARGET="${TAURI_TARGET:-}"

usage() {
  cat <<'EOF'
Usage: ./scripts/build-linux.sh [OPTIONS]

Options:
  --target TRIPLE  Build for the specified Tauri target (default: TAURI_TARGET)
  --skip-verify    Skip running ./scripts/verify-all.sh before bundling
  -h, --help       Show this help message and exit
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --target)
      [[ -n "${2:-}" && "$2" != -* ]] || { usage >&2; exit 2; }
      TARGET="$2"
      shift 2
      ;;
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

if [[ "$(uname -s)" != "Linux" ]]; then
  echo -e "${RED}[ERROR] Linux is required to package .deb and .AppImage bundles.${NC}" >&2
  exit 1
fi

echo -e "${BLUE}==============================================================================${NC}"
echo -e "${BLUE} FlashPulse Drive - Linux (.deb / .AppImage) Build                            ${NC}"
echo -e "${BLUE}==============================================================================${NC}"

if [[ "$SKIP_VERIFY" == "true" ]]; then
  echo -e "${YELLOW}[SKIPPED] Skipping ./scripts/verify-all.sh (--skip-verify passed)${NC}"
else
  echo -e "\n${BLUE}==> Running verification suite (./scripts/verify-all.sh)...${NC}"
  ./scripts/verify-all.sh
fi

BUILD_ARGS=(tauri build --bundles deb,appimage)
if [[ -n "$TARGET" ]]; then
  BUILD_ARGS+=(--target "$TARGET")
fi

echo -e "\n${BLUE}==> Building Linux .deb and .AppImage bundles...${NC}"
APPIMAGE_EXTRACT_AND_RUN=1 npx "${BUILD_ARGS[@]}"

BUNDLE_BASE="${REPO_ROOT}/target"
if [[ -n "$TARGET" ]]; then
  BUNDLE_BASE="${BUNDLE_BASE}/${TARGET}"
fi
BUNDLE_BASE="${BUNDLE_BASE}/release/bundle"

echo -e "\n${GREEN}[PASS] Linux packages generated:${NC}"
shopt -s nullglob
FOUND=0
for pkg in "${BUNDLE_BASE}/deb/"*.deb "${BUNDLE_BASE}/appimage/"*.AppImage \
           "${REPO_ROOT}/src-tauri/target/release/bundle/deb/"*.deb \
           "${REPO_ROOT}/src-tauri/target/release/bundle/appimage/"*.AppImage; do
  FOUND=1
  SIZE="$(stat -c%s "$pkg")"
  SHA="$(sha256sum "$pkg" | awk '{print $1}')"
  echo "  - ${pkg} (${SIZE} bytes) sha256=${SHA}"
done

if [[ "$FOUND" -eq 0 ]]; then
  echo -e "${RED}[ERROR] No .deb or .AppImage artifacts found under ${BUNDLE_BASE}${NC}" >&2
  exit 1
fi
