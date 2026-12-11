#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
case ${BASH_VERSINFO[5]} in
  arm64-apple-darwin*|aarch64-apple-darwin*) platform=macos-aarch64 ;;
  x86_64-*-linux*) platform=linux-x86_64 ;;
  aarch64-*-linux*) platform=linux-aarch64 ;;
  *) echo "Unsupported template check platform ${BASH_VERSINFO[5]}" >&2; exit 2 ;;
esac
exec "tests/checks/bin/$platform" check "$0" "$@"
