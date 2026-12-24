#!/usr/bin/env bash
# Exercise the Bash issued by the landing job with isolated command doubles.
set -euo pipefail
workflow='scaffold/.github/workflows/{%if(check_landed_dependencies)%}check-landed-dependency.yml{%endif%}'
mkdir -p .chrono-harness/state
tmp=$(mktemp -d "$PWD/.chrono-harness/state/landing.XXXXXXXX")
trap 'rm -rf "$tmp"' EXIT
export GITHUB_WORKSPACE="$tmp/with spaces" GITHUB_OUTPUT="$tmp/output"
export BASE=aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa CANDIDATE=bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
export REPORT_READER="$tmp/reader"
mkdir -p "$GITHUB_WORKSPACE/host/.chrono-harness/bin" "$GITHUB_WORKSPACE/landing"
awk -v dir="$tmp" '
  /^      - / { step = ""; active = 0 }
  /^        id: (prepare|check|landing)$/ { step = $2 }
  /^        run: \|$/ && step != "" { active = 1; next }
  active && /^          / { print substr($0, 11) > (dir "/" step) }
' "$workflow"

cat > "$tmp/double" <<'SH'
#!/bin/sh
set -eu
case "$0" in
    */chrono-harness)
        test "$#" = 1 && test "$1" = selected-host-config-v1 || exit 91
        read -r config
        case "$config" in
            '".chrono-harness/config.json"') echo select; echo host >&3 ;;
            '".chrono-harness/ci/check.json"') echo profile; echo profile >&3 ;;
            *) exit 92 ;;
        esac ;;
    */chrono-worktree)
        test "$#" = 11 && test "$*" = "start --host-root . --config .chrono-harness/worktree.json --kind integration --name dependency-landing --path $GITHUB_WORKSPACE/landing" || exit 93
        echo create >&3
        if test "$fault" = create; then exit 27; fi ;;
    */check.sh)
        test "$#" = 0 && test "$PWD" = "$GITHUB_WORKSPACE/$want" || exit 94
        echo check >&3
        if test "$fault" = check; then echo 'check failed' >&2; exit 31; fi ;;
    */reader)
        test "$#" = 7 && test "$*" = "landed-report $BASE $CANDIDATE --runner .chrono-harness/bin/chrono-harness --upload-prefix landing" || exit 95
        echo full >&3
        if test "$fault" = report; then exit 28; fi ;;
    *) exit 96 ;;
esac
SH
chmod +x "$tmp/double"
for exe in "$REPORT_READER" "$GITHUB_WORKSPACE/host/.chrono-harness/bin/"chrono-{harness,worktree} "$GITHUB_WORKSPACE/"{host,landing}/check.sh; do
    ln -s "$tmp/double" "$exe"
done

git() {
    case "$*" in
        'rev-parse HEAD')
            if [[ "$PWD" == "$GITHUB_WORKSPACE/host" ]]; then
                echo detached >&3; echo "$CANDIDATE"
            elif [[ "$advanced" = yes ]]; then
                echo candidate >&3; echo "$end"
            else
                echo base >&3; echo "$start"
            fi ;;
        'rev-parse HEAD^1') echo parent >&3; echo "$parent" ;;
        "update-ref refs/heads/dev $BASE") echo bind >&3 ;;
        "remote set-url origin $GITHUB_WORKSPACE/host") echo redirect >&3 ;;
        "merge --ff-only $CANDIDATE")
            echo advance >&3
            if [[ "$fault" == merge ]]; then return 29; fi
            advanced=yes ;;
        *) return 97 ;;
    esac
}
jq() {
    local input
    read -r input
    case "$*:$input" in
        '-ec .canonical_check.profile | strings:select')
            if [[ "$fault" == profile ]]; then return 30; fi
            echo "$profile" ;;
        '-er .schema // .schema_version:select') echo 5 ;;
        '-er .schema // .schema_version:profile') echo "$schema" ;;
        *) return 98 ;;
    esac
}
python3() {
    test "$*" = "../workflow/.github/landed_report.py $BASE $CANDIDATE"
    echo scoped >&3
}
run_case() {
    local schema=$1 fault=$2 expected=$3 trace=$4 advanced=no parent=$BASE start=$BASE end=$CANDIDATE
    local profile='".chrono-harness/ci/check.json"' want=landing
    case "$schema" in
        current) profile='".chrono-harness/config.json"' ;;
        chrono-ci-check/*) want=host ;;
    esac
    case "$fault" in
        parent) parent=$CANDIDATE ;;
        start) start=$CANDIDATE ;;
        end) end=$BASE ;;
    esac
    export fault want
    : >"$GITHUB_OUTPUT"
    set +e
    (
        set -e
        cd "$GITHUB_WORKSPACE/host"
        PATH=/nonexistent
        . "$tmp/prepare"
        IFS= read -r root <"$GITHUB_OUTPUT"
        CHECK_ROOT=${root#root=}
        test "$CHECK_ROOT" = "$want"
        cd "$GITHUB_WORKSPACE/$CHECK_ROOT"
        # GitHub runs the reader even after a failed check. Neither exit may be lost.
        set +e
        ( . "$tmp/check" )
        check_exit=$?
        ( set -e; . "$tmp/landing" )
        reader_exit=$?
        if (( check_exit )); then exit "$check_exit"; fi
        exit "$reader_exit"
    ) 3>"$tmp/calls" >"$tmp/out" 2>"$tmp/err"
    local code=$?
    set -e
    if [[ "$code" != "$expected" || "$(paste -sd ' ' "$tmp/calls")" != "$trace" ]]; then
        echo "unexpected $schema/$fault exit $code" >&2
        cat "$tmp/calls" "$tmp/err" >&2
        exit 1
    fi
    test ! -s "$tmp/out"
    case "$fault" in
        check) test "$(cat "$tmp/err")" = 'check failed' ;;
        *) if [[ "$schema" == unsupported ]]; then
               test "$(cat "$tmp/err")" = 'Unsupported local check profile: unsupported'
           else
               test ! -s "$tmp/err"
           fi ;;
    esac
    if [[ "$trace" == *check* ]]; then
        if [[ "$want" == host ]]; then
            test "$(cat "$GITHUB_OUTPUT")" = root=host
        else
            test "$(grep -c '^landing/' "$GITHUB_OUTPUT")" = 5
            for file in plan.json launch.json result.json stdout stderr; do
                grep -q "/$file$" "$GITHUB_OUTPUT"
            done
        fi
    fi
}
bound='detached parent host bind redirect create base'
for version in v1 v2 v3; do
    run_case "chrono-ci-check/$version" ok 0 'detached parent host profile bind redirect check scoped'
done
run_case 5 ok 0 'detached parent host profile bind redirect create base advance candidate check full'
run_case current ok 0 "$bound advance candidate check full"
run_case unsupported ok 2 'detached parent host profile bind redirect'
run_case current parent 1 'detached parent'
run_case current profile 30 'detached parent host'
run_case current create 27 'detached parent host bind redirect create'
run_case current start 1 "$bound"
run_case current merge 29 "$bound advance"
run_case current end 1 "$bound advance candidate"
run_case current check 31 "$bound advance candidate check full"
run_case current report 28 "$bound advance candidate check full"
