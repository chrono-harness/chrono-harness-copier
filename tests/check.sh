#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
if [ "${1-}" != --release-diagnostics ]; then
    sh tests/test-fetch.sh
    sh tests/test-maintenance.sh
    bash tests/test-landing.sh
fi
binary=$(sh tests/checks.sh checks)
sh tests/checks.sh diagnostics
COPIER_TEST_PYTHON=$(command -v python3)
export COPIER_TEST_PYTHON
exec "$binary" check "$0" "$@"
