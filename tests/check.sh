#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
sh tests/test-fetch.sh
sh tests/test-maintenance.sh
binary=$(sh tests/checks.sh checks)
exec "$binary" check "$0" "$@"
