#!/bin/sh
# Select the executable from the host OS. The Rust program observes the caller's PATH.
case "$(/usr/bin/uname -sm)" in
    'Linux x86_64') platform=linux-x86_64 ;;
    'Darwin arm64') platform=macos-aarch64 ;;
    *) echo "Unsupported hosted platform" >&2; exit 1 ;;
esac
exec ".chrono-harness/ci/seeds/chrono-host-bootstrap-$platform" "$@"
