#!/bin/sh
# Select the executable from the host OS. The Rust program observes the caller's PATH.
case "$(/usr/bin/uname -sm)" in
    'Linux x86_64') platform=linux-x86_64 digest=fd263be3a543c35f8f53986e18f198dace0a082671ba1b19d88537aa279540e3 ;;
    'Darwin arm64') platform=macos-aarch64 digest=c1102dde5f37ac1fbf186d6f79fd5b75e79b2fcd49ff335dfabad41624891b51 ;;
    *) echo "Unsupported hosted platform" >&2; exit 1 ;;
esac
. .chrono-harness/installer/fetch.sh
run_release_tool host-bootstrap v0.1.23 "chrono-host-bootstrap-$platform" "$digest" "$@"
