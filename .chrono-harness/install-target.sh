# Generated from verification/install_target.rs.
validate_target() {
    target_flags=
    for target_test in -L -e -f; do
        if test "$target_test" "$resolved"; then
            target_flags="$target_flags"1
        else
            target_flags="$target_flags"0
        fi
    done
    case "$target_flags" in
        010) fail "Expected a regular installation selection: $resolved" ;;
        100) fail "Expected a regular installation selection: $resolved" ;;
        101) fail "Expected a regular installation selection: $resolved" ;;
        110) fail "Expected a regular installation selection: $resolved" ;;
        111) fail "Expected a regular installation selection: $resolved" ;;
    esac
}
