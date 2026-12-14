#!/bin/sh
set -eu
. .chrono-harness/installer/fetch.sh
mktemp() { printf '%s\n' /dev/null; }
rm() { [ "$*" = "-f -- /dev/null" ]; }
curl() {
    [ "$*" = "-q --proto =https --proto-redir =https -fsSL -o /dev/null https://github.com/chrono-harness/chrono-harness-test/releases/download/v1/test-demo" ] || return 91
    return "$download"
}
shasum() {
    [ "$*" = "-a 256" ] || return 92
    printf '%s  -\n' "$checksum"
    return "$hash"
}
# Stop before execution. Only bytes matching the full expected digest may reach chmod.
chmod() { [ "$*" = "700 /dev/null" ] || return 93; return 17; }
check() {
    download=$1 hash=$2 checksum=$3 status=0
    message=$(run_release_tool test v1 test-demo good 2>&1) || status=$?
    [ "$status" = "$4" ] && [ "$message" = "$5" ] || {
        printf 'unexpected fetch result %s %s\n' "$status" "$message" >&2
        exit 1
    }
}
check 22 0 good 22 ''
check 0 9 good 9 ''
check 0 0 good-more 1 'SHA-256 mismatch for test-demo'
check 0 0 good 17 ''
