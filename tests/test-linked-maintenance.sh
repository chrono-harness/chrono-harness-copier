#!/bin/sh
set -eu

# All external calls, including filesystem probes, are strict shell doubles.
exercise() (
    scenario=$1
    main='/main tree'
    linked='/linked * tree'
    here=$main
    target=.chrono-harness/state/copier-tests
    inc=$target/debug/incremental
    hash=6d9d1d216e0f83abc5e5662ca62c92b4f23009466b54fa27321a69acdb778bb2
    CHRONO_PROCESS_FDS=12,13
    set -- --cargo-incremental "$target" "$linked"
    case $scenario in
        no_lease) unset CHRONO_PROCESS_FDS ;;
        empty_lease) CHRONO_PROCESS_FDS= ;;
        self) set -- "$1" "$target" "$main" ;;
        relative) set -- "$1" "$target" relative ;;
        missing) set -- ;;
        extra) set -- "$@" x ;;
        mode) set -- --other "$target" "$linked" ;;
        absolute) set -- "$1" "/$target" "$linked" ;;
        traversal) set -- "$1" ".chrono-harness/state/../copier-tests" "$linked" ;;
        nested) set -- "$1" ".chrono-harness/state/a/copier-tests" "$linked" ;;
        no_name) set -- "$1" ".chrono-harness/state/" "$linked" ;;
        other_root) set -- "$1" "target/copier-tests" "$linked" ;;
        other_cache) set -- "$1" ".chrono-harness/state/preparation" "$linked" ;;
        glob) set -- "$1" ".chrono-harness/state/*-tests" "$linked" ;;
    esac
    pwd() {
        [ "$*" = -P ] || exit 90
        printf '%s\n' "$here"
    }
    cd() {
        [ "$#" = 2 ] && [ "$1" = -P ] || exit 91
        case "$here/$2" in
            "$main/$linked") here=$linked
                if [ "$scenario" = alias ]; then here=/replacement; fi ;;
            "$linked/$inc") here=$linked/$inc
                if [ "$scenario" = nested_alias ]; then here=/elsewhere; fi ;;
            *) exit 92 ;;
        esac
    }
    command() {
        if IFS= read -r line || [ -n "$line" ]; then exit 93; fi
        case $scenario in
            linux) stat_flag=-c; find_root="find . -regextype posix-extended" ;;
            *) stat_flag=-f; find_root="find -E ." ;;
        esac
        case "$*" in
            'uname -sm')
                case $scenario in
                    linux) echo 'Linux x86_64' ;;
                    unsupported) echo 'Unknown arm64' ;;
                    *) echo 'Darwin arm64' ;;
                esac ;;
            "test -d $inc") [ "$scenario" != absent ] ;;
            "test -f $target/CACHEDIR.TAG") [ "$scenario" != unmarked ] ;;
            "test -f $target/debug/.cargo-lock") [ "$scenario" != no_lock ] ;;
            "test -L $target/CACHEDIR.TAG") [ "$scenario" = tag_link ] ;;
            "test -L $target/debug/.cargo-lock") [ "$scenario" = lock_link ] ;;
            "shasum -a 256 $target/CACHEDIR.TAG"|"sha256sum $target/CACHEDIR.TAG")
                case "$scenario/$1" in linux/sha256sum) ;; linux/*|*/sha256sum) exit 94 ;; esac
                [ "$scenario" != hash_error ] || return 15
                if [ "$scenario" = bad_tag ]; then echo 'bad tag'; else echo "$hash  tag"; fi ;;
            "stat $stat_flag %d:%i $inc")
                if [ "$scenario" = stat_error ]; then return 21; fi
                if [ "$scenario" = volume ]; then echo 2:45; else echo 1:45; fi ;;
            "stat $stat_flag %d:%i .")
                if [ "$scenario" = changed_identity ] && [ "$here" != "$linked" ]; then return 22; fi
                if [ "$here" = "$linked" ]; then echo 1:17
                elif [ "$scenario" = replaced ]; then echo 1:46
                else echo 1:45; fi ;;
            "git -C $inc rev-parse --show-toplevel")
                if [ "$scenario" = owner_error ]; then return 17; fi
                if [ "$scenario" = nested_repo ]; then echo "$linked/$target"; else echo "$linked"; fi ;;
            "git --literal-pathspecs ls-files --cached --with-tree=HEAD -- $inc")
                if [ "$scenario" = index_error ]; then return 16; fi
                if [ "$scenario" = tracked ]; then echo "$inc/a.o"; fi ;;
            "lsof -nP +D $target/debug")
                case $scenario in
                    busy) echo reader ;;
                    probe_error) echo error >&2; return 1 ;;
                    probe_failure) return 17 ;;
                    *) return 1 ;;
                esac ;;
            'find . -xdev ( -type l -o -name .git -o ! -mmin +1440 -o ! -cmin +1440 ) -print')
                [ "$here" = "$linked/$inc" ] || exit 96
                case $scenario in
                    recent|boundary|new_metadata|nested_git|link) echo ./protected ;;
                    scan_error) return 18 ;;
                esac ;;
            "$find_root -xdev -type f -links 1 -mmin +1440 -cmin +1440 -regex "*)
                [ "$here" = "$linked/$inc" ] || exit 97
                while [ "$1" != -regex ]; do shift; done
                [ "$2" = './[a-zA-Z0-9_]+-[a-z0-9]+/s-[a-z0-9]+-[a-z0-9]+-[a-z0-9]+/([a-z0-9]+[.](o|pre-lto[.]bc)|(dep-graph|query-cache|work-products|thin-lto-past-keys)[.]bin)' ] || exit 98
                shift 2
                case "$*" in
                    '-delete -print')
                        case $scenario in
                            linux|mac|remaining|readback_error) printf './a.o\n./b.o\n' ;;
                            historical)
                                n=0
                                while [ "$n" -lt 262 ]; do
                                    printf './crate-a/s-a-b-c/%s.o\n' "$n"
                                    n=$((n+1))
                                done ;;
                            interrupted) echo ./a.o; echo interrupted >&2; return 19 ;;
                            empty|hardlink|unknown) return 0 ;;
                            *) exit 99 ;;
                        esac ;;
                    -print)
                        if [ "$scenario" = remaining ]; then echo ./b.o; fi
                        if [ "$scenario" = readback_error ]; then return 20; fi ;;
                    *) exit 100 ;;
                esac ;;
            *) printf 'unexpected command %s\n' "$*" >&2; exit 101 ;;
        esac
    }
    . ./.chrono-harness/maintain-linked.sh
)

check() {
    actual=$(
        {
            code=0
            err=$(exercise "$1" </dev/null 2>&1 >&3) || code=$?
            printf '|%s|%s' "$code" "$err"
        } 3>&1
    )
    expected="${3:+$3
}|$2|$4"
    if [ "$actual" != "$expected" ]; then
        printf '%s expected <%s> got <%s>\n' "$1" "$expected" "$actual" >&2
        exit 1
    fi
}
for os in mac linux; do
    check "$os" 0 'cargo incremental files removed 2 in .chrono-harness/state/copier-tests' ''
done
check historical 0 'cargo incremental files removed 262 in .chrono-harness/state/copier-tests' ''
for reason in empty hardlink unknown; do
    check "$reason" 0 'cargo incremental files removed 0 in .chrono-harness/state/copier-tests' ''
done
for reason in missing extra mode relative self no_lease empty_lease unsupported alias nested_alias replaced \
    absolute traversal nested no_name other_root other_cache glob; do
    check "$reason" 2 '' 'linked scratch requires a leased physical checkout and a registered test cache'
done
for reason in absent unmarked bad_tag no_lock tag_link lock_link tracked volume busy recent boundary new_metadata nested_repo nested_git link; do
    check "$reason" 0 '' ''
done
check hash_error 15 '' ''
check index_error 16 '' ''
check owner_error 17 '' ''
check scan_error 18 '' ''
check probe_error 2 '' 'cannot verify Cargo readers'
check probe_failure 2 '' 'cannot verify Cargo readers'
check interrupted 19 '' 'interrupted'
check remaining 2 '' 'incremental files remain after cleanup'
check readback_error 20 '' ''
check stat_error 21 '' ''
check changed_identity 22 '' ''
