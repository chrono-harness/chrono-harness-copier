#!/bin/sh
set -eu
root=$(CDPATH= cd -- "$(dirname "$0")/.." && pwd -P)
target="$root/.chrono-harness/state/copier-tests"
# Keep final binaries available to readers after the host releases check preparation.
export CARGO_BUILD_BUILD_DIR="$root/.chrono-harness/state/preparation/copier-cargo"
case $1 in
    diagnostics)
        rustc -Vv
        cargo --version
        python3 --version
        cargo build --locked --release --manifest-path "$root/release-diagnostics/Cargo.toml" --target-dir "$target"
        exit 0 ;;
    checks) name=chrono-copier-checks ;;
    roadmap) name=chrono-copier-roadmap-test ;;
    *) exit 2 ;;
esac
cargo build --locked --quiet --manifest-path "$root/tests/$1/Cargo.toml" --target-dir "$target"
printf '%s\n' "$target/debug/$name"
