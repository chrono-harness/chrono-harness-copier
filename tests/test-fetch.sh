#!/bin/sh
set -eu

# Exercise the checkout's release scripts without downloading or importing a library.
check_diagnostics() (
    platform=$1 fixture_sum=$2 want_status=$3
    name=release_diagnostics-$platform.abi3.so
    source_url=https://github.com/chrono-harness/chrono-harness-copier/releases/download/v0.1.88/$name
    dir=$(mktemp -d "$PWD/.chrono-harness/state/diagnostics.XXXXXXXX")
    trap 'rm -rf "$dir"' EXIT
    module=$dir/release_diagnostics.abi3.so
    check_fixture() {
        IFS= read -r line && [ "$line" = "$name" ] &&
            ! IFS= read -r extra && [ -z "$extra" ]
    }
    curl() {
        [ "$#" = 9 ] && [ "$1 $2 $3 $4 $5 $6 $7" = '-q --proto =https --proto-redir =https -fsSL -o' ] &&
            [ "$8" = "$module" ] && [ "$9" = "$source_url" ] || return 91
        printf '%s\n' "$name" > "$8" || return 92
        printf 'curl\n' >&3
    }
    shasum() {
        [ "$#" = 2 ] && [ "$1" = -a ] && [ "$2" = 256 ] || return 93
        check_fixture || return 94
        printf 'shasum\n' >&3
        printf '%s  -\n' "$fixture_sum"
    }
    status=0
    set -- "$PWD" "$platform" "$dir"
    # Capture calls on fd 3 even when fetch.sh captures shasum's stdout.
    trace=$(
        PATH=/dev/null
        . ./.github/release/diagnostics.sh 3>&1 2>&1 >"$dir/stdout" </dev/null
    ) || status=$?
    want='curl
shasum'
    if [ "$want_status" = 1 ]; then
        want="$want
SHA-256 mismatch for $name"
    fi
    [ "$status" = "$want_status" ] && [ "$trace" = "$want" ] &&
        [ ! -s "$dir/stdout" ] && check_fixture < "$module" || {
        printf '%s expected exit %s, got %s (%s)\n' "$platform" "$want_status" "$status" "$trace" >&2
        exit 1
    }
)

# Independent SHA-256 values from Copier v0.1.88 assets 878960251, 878960249, 878960250.
linux_x86=1072d494aa65cc4d1e4d1d2ad04cb960dceddc0a7caf048f329f2bad849b5289
linux_arm=d8d0fd9a974434415024108b43124afc3bce35227be4307a2dc3f3bf4815d92c
darwin_arm=1439fb00cc5dc43bff23edd1d1185826750e349bb42165bb7a2146130924ec85
mkdir -p .chrono-harness/state
check_diagnostics linux-x86_64 "$linux_x86" 0
check_diagnostics linux-aarch64 "$linux_arm" 0
check_diagnostics darwin-arm64 "$darwin_arm" 0
check_diagnostics linux-x86_64 "$linux_arm" 1
check_diagnostics linux-aarch64 "$linux_x86" 1
check_diagnostics darwin-arm64 "$linux_arm" 1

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
