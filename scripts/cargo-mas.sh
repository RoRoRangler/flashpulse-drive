#!/usr/bin/env bash
# Tauri invokes this runner from src-tauri for the Mac App Store configuration.
set -euo pipefail
case "${1:-}" in
  build) shift; exec cargo build --no-default-features "$@" ;;
  *) exec cargo "$@" ;;
esac
