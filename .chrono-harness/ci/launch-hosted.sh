#!/bin/sh
# Select the executable from the host OS. The Rust program observes the caller's PATH.
case "$(/usr/bin/uname -sm)" in
    'Linux x86_64') platform=linux-x86_64 digest=bb48d361d8fbbba73a708246e62e013da13d495055090f0cab22f1fc70e0daf3 ;;
    'Darwin arm64') platform=macos-aarch64 digest=727565b267869ed0e7df9295157fd0814cdb374fee7cd2403daea841a47daff4 ;;
    *) echo "Unsupported hosted platform" >&2; exit 1 ;;
esac
. .chrono-harness/installer/fetch.sh
run_release_tool host-bootstrap v0.1.30 "chrono-host-bootstrap-$platform" "$digest" "$@"
