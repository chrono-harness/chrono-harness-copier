#!/bin/sh
set -eu
script=${1:-"scaffold/.chrono-harness/{% import 'render-tools.jinja' as render with context %}{% if render.managed %}setup-maintenance.sh{% endif %}.jinja"}
git() {
    case "$*" in
        "rev-parse --show-toplevel") pwd -P ;;
        "rev-parse --absolute-git-dir") printf '%s\n' "$metadata" ;;
        "rev-parse --path-format=absolute --git-common-dir") printf '%s\n' "/main/.git" ;;
        "ls-files --error-unmatch -- .chrono-harness/config.json .chrono-harness/worktree.json .chrono-harness/cleanup.json .chrono-harness/maintenance-worker.toml")
            return "$tracked" ;;
        "diff --quiet HEAD -- .chrono-harness/config.json .chrono-harness/worktree.json .chrono-harness/cleanup.json .chrono-harness/maintenance-worker.toml")
            return "$changed" ;;
        *) return 88 ;;
    esac
}
mise() {
    [ "$#" -ge 10 ] || return 89
    [ "$1 $2 $3 $4 $5 $6" = 'exec -- chrono-worktree host-maintenance-install --host-root .' ] || return 89
    shift 6
    [ "$1 $2 $3 $4" = '--label-prefix chrono.worktree --worker-pin .chrono-harness/maintenance-worker.toml' ] || return 89
    shift 4
    if [ -n "${CHRONO_WORKTREE_SCOPE-}" ]; then
        [ "$#" = 2 ] && [ "$1" = --scope ] && [ "$2" = "$CHRONO_WORKTREE_SCOPE" ] || return 94
    else
        [ "$#" = 0 ] || return 89
    fi
    printf 'install\n'
    return "$manager"
}
verify_install() {
    metadata=$1 tracked=$2 changed=$3 manager=$4
    code=0
    output=$(. "$script" 2>&1) || code=$?
    if [ "$code" != "$5" ] || [ "$output" != "$6" ]; then
        printf 'case %s expected %s %s got %s %s\n' "$*" "$5" "$6" "$code" "$output" >&2
        exit 1
    fi
}
unset CI GITHUB_ACTIONS CHRONO_WORKTREE_TIMER CHRONO_WORKTREE_SCOPE
verify_install /main/.git 0 0 0 0 install
verify_install /main/.git 0 0 17 17 install
verify_install /main/.git/worktrees/task 0 0 0 0 ''
(CI=1 verify_install /main/.git 0 0 0 0 '')
(GITHUB_ACTIONS=true verify_install /main/.git 0 0 0 0 '')
(CHRONO_WORKTREE_TIMER=off verify_install /main/.git 0 0 0 0 '')
verify_install /main/.git 1 0 0 0 'Commit the maintenance inputs and rerun setup.'
verify_install /main/.git 0 1 0 0 'Commit the maintenance inputs and rerun setup.'
verify_install /main/.git 0 128 0 128 ''
verify_install /main/.git 128 0 0 128 ''
CHRONO_WORKTREE_SCOPE='/private/host scope/*.json'
verify_install /main/.git 0 0 0 0 install
verify_install /main/.git 0 0 17 17 install
verify_install /main/.git/worktrees/task 0 0 0 0 ''
(CI=1 verify_install /main/.git 0 0 0 0 '')
(CHRONO_WORKTREE_TIMER=off verify_install /main/.git 0 0 0 0 '')
verify_install /main/.git 0 1 0 0 'Commit the maintenance inputs and rerun setup.'
