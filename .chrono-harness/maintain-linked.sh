#!/bin/sh
set -eu

bad_target() {
    printf '%s\n' 'linked scratch requires a leased physical checkout and a registered test cache' >&2
    exit 2
}

# Worktree verifies the committed program, supplies the fixed arguments,
# appends the physical checkout and holds both leases through readback.
[ "$#" = 3 ] && [ "$1" = --cargo-incremental ] && [ -n "${CHRONO_PROCESS_FDS-}" ] || bad_target
case $2 in .chrono-harness/state/?*-tests) cache=$2 ;; *) bad_target ;; esac
case ${cache#.chrono-harness/state/} in *[!a-zA-Z0-9_-]*) bad_target ;; esac
case $3 in /*) checkout=$3 ;; *) bad_target ;; esac
root=$(pwd -P) || bad_target
[ "$root" != "$checkout" ] || bad_target
platform=$(command uname -sm) || bad_target
case $platform in 'Darwin arm64'|'Linux x86_64') ;; *) bad_target ;; esac
cd -P "$checkout" && [ "$(pwd -P)" = "$checkout" ] || bad_target

physical_id() {
    case $platform in
        'Darwin arm64') command stat -f %d:%i "$1" ;;
        'Linux x86_64') command stat -c %d:%i "$1" ;;
    esac
}

# Worktree excludes active checkouts and holds both leases. Additional
# readers, nested repositories, links and recent writes veto this cache.
dir=$cache/debug/incremental
command test -d "$dir" || exit 0
(cd -P "$dir" && [ "$(pwd -P)" = "$checkout/$dir" ]) || bad_target
origin=$(physical_id .) || exit "$?"
identity=$(physical_id "$dir") || exit "$?"
[ "${origin%:*}" = "${identity%:*}" ] || exit 0
for marker in "$cache/CACHEDIR.TAG" "$cache/debug/.cargo-lock"; do
    command test -f "$marker" || exit 0
    if command test -L "$marker"; then exit 0; fi
done
case $platform in
    'Darwin arm64') tag=$(command shasum -a 256 "$cache/CACHEDIR.TAG") || exit "$?" ;;
    'Linux x86_64') tag=$(command sha256sum "$cache/CACHEDIR.TAG") || exit "$?" ;;
esac
# Exact Cargo cache signature and producer, including its explanatory lines.
[ "${tag%% *}" = 6d9d1d216e0f83abc5e5662ca62c92b4f23009466b54fa27321a69acdb778bb2 ] || exit 0
owner=$(command git -C "$dir" rev-parse --show-toplevel) || exit "$?"
[ "$owner" = "$checkout" ] || exit 0
tracked=$(command git --literal-pathspecs ls-files --cached --with-tree=HEAD -- "$dir") || exit "$?"
[ -z "$tracked" ] || exit 0
# Include Cargo's build lock files and executables in the reader check.
result=0
readers=$(command lsof -nP +D "$cache/debug" 2>&1) || result=$?
if [ "$result" = 0 ]; then exit 0; fi
if [ "$result" != 1 ] || [ -n "$readers" ]; then
    printf '%s\n' 'cannot verify Cargo readers' >&2
    exit 2
fi
cd -P "$dir" && [ "$(pwd -P)" = "$checkout/$dir" ] || bad_target
veto=$(command find . -xdev \( -type l -o -name .git -o ! -mmin +1440 -o ! -cmin +1440 \) -print) || exit "$?"
[ -z "$veto" ] || exit 0
observed=$(physical_id .) || exit "$?"
[ "$identity" = "$observed" ] || bad_target
# Never clean the whole target. Failure executables and linked metadata
# remain recoverable, as do lock files and any unknown entries.
pattern='./[a-zA-Z0-9_]+-[a-z0-9]+/s-[a-z0-9]+-[a-z0-9]+-[a-z0-9]+/([a-z0-9]+[.](o|pre-lto[.]bc)|(dep-graph|query-cache|work-products|thin-lto-past-keys)[.]bin)'
case $platform in
    'Darwin arm64') set -- -E . ;;
    'Linux x86_64') set -- . -regextype posix-extended ;;
esac
set -- "$@" -xdev -type f -links 1 -mmin +1440 -cmin +1440 -regex "$pattern"
removed=$(command find "$@" -delete -print) || exit "$?"
# BSD find can print a match even when unlink failed.
remaining=$(command find "$@" -print) || exit "$?"
if [ -n "$remaining" ]; then
    printf '%s\n' 'incremental files remain after cleanup' >&2
    exit 2
fi
# The matching alphabet excludes whitespace and glob characters.
count=0
for file in $removed; do count=$((count + 1)); done
printf 'cargo incremental files removed %s in %s\n' "$count" "$cache"
