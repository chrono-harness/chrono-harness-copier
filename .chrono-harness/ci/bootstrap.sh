#!/bin/sh
set -eu

# The native workflow runs this script before any mise tools are on PATH.
# Each hosted job has its own runner temporary directory. Publish the same tool path
# in every unit so their captured business environments can be compared.
stage="${RUNNER_TEMP:?missing Actions temporary directory}/chrono-mise"
mkdir -p -m 700 "$stage"
case "$(uname -s)-$(uname -m)" in
    Linux-x86_64) platform=linux-x86_64; asset=linux-x64; digest=9c12c24f5eac6b6357e5265e2629166cc3005459037f5d747680a99e375ff2ab ;;
    Darwin-arm64) platform=macos-aarch64; asset=macos-arm64; digest=87b2bd5a1b88a612ee8856df23499404b115870b5a8a8e008763c7cd51c8d412 ;;
    *) echo "Unsupported hosted platform" >&2; exit 1 ;;
esac
config=$(jq -er --arg platform "$platform" '.platforms[$platform]' .chrono-harness/config.json)
# Both active Ubuntu images run this check. Install the binutils release whose
# assembler and linker are declared in the Linux business configuration.
if [ "$asset" = linux-x64 ]; then
    uv_version=$(jq -r '.tools[] | select(.id == "uv") | .expected_version | split(" ")[1]' "$config")
    if [ -n "$uv_version" ]; then
        pipx install --force "uv==$uv_version"
        pipx environment --value PIPX_BIN_DIR >> "$GITHUB_PATH"
    fi
    binutils_version=2.42-4ubuntu2.11
    if [ "$(dpkg-query -W -f='${Version}' binutils-x86-64-linux-gnu)" != "$binutils_version" ]; then
        sources="$stage/binutils.list"
        printf '%s\n' \
            'deb [arch=amd64 signed-by=/usr/share/keyrings/ubuntu-archive-keyring.gpg] https://archive.ubuntu.com/ubuntu noble-updates main' \
            'deb [arch=amd64 signed-by=/usr/share/keyrings/ubuntu-archive-keyring.gpg] https://snapshot.ubuntu.com/ubuntu/20261129T000000Z/ noble-updates main' > "$sources"
        set -- -o "Dir::Etc::sourcelist=$sources" -o Dir::Etc::sourceparts=- -o APT::Get::List-Cleanup=false -o Acquire::Retries=2
        sudo apt-get "$@" update
        sudo apt-get "$@" install --yes --no-remove --no-install-recommends "binutils=$binutils_version"
    fi
fi
curl --fail --silent --show-error --location "https://github.com/jdx/mise/releases/download/v2026.11.12/mise-v2026.11.12-$asset" --output "$stage/mise"
(cd "$stage" && printf '%s  mise\n' "$digest" | shasum -a 256 -c -)
chmod 700 "$stage/mise"
export PATH="$stage:$PATH"
mise trust
bin=.chrono-harness/bin
[ ! -L "$bin" ] || { echo "Invalid tool directory: $bin" >&2; exit 1; }
mkdir -p "$bin"
programs=$(jq -er '.tools[].program | select(startswith(".chrono-harness/bin/"))' "$config")
if jq -e '.policy.execution_diagnostics == "chrono-log-stderr/v1"' .chrono-harness/ci/check.json >/dev/null; then
    programs="$programs
$bin/chrono-diagnostics"
fi
set -- rust
while IFS= read -r program; do
    name=${program#"$bin"/}
    case "$name" in */*|""|.|..) echo "Invalid registered tool: $program" >&2; exit 1 ;; esac
    [ "$name" = mise ] || set -- "$@" "http:$name"
done <<EOF
$programs
EOF
mise install "$@"
while IFS= read -r program; do
    name=${program##*/}
    if [ "$name" = mise ]; then installed="$stage/mise"; else installed=$(mise which "$name"); fi
    if [ -e "$program" ] && [ ! -L "$program" ]; then
        echo "File occupies registered tool: $program" >&2; exit 1
    fi
    ln -sfn "$installed" "$program"
done <<EOF
$programs
EOF
printf '%s\n' "$stage" >> "$GITHUB_PATH"
mise bin-paths >> "$GITHUB_PATH"
