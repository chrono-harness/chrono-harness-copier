#!/bin/sh
. "$1/.chrono-harness/installer/fetch.sh"
case $2 in
    darwin-arm64) digest=1439fb00cc5dc43bff23edd1d1185826750e349bb42165bb7a2146130924ec85 ;;
    linux-aarch64) digest=d8d0fd9a974434415024108b43124afc3bce35227be4307a2dc3f3bf4815d92c ;;
    linux-x86_64) digest=1072d494aa65cc4d1e4d1d2ad04cb960dceddc0a7caf048f329f2bad849b5289 ;;
    *) echo "Unsupported release platform $2" >&2; exit 1 ;;
esac
fetch_release_asset copier v0.1.88 "release_diagnostics-$2.abi3.so" "$digest" "$3/release_diagnostics.abi3.so"
