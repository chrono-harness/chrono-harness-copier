#!/bin/sh
set -eu

# The native workflow runs this script before any mise tools are on PATH.
# Each hosted job has its own runner temporary directory. Publish the same tool path
# in every unit so their captured business environments can be compared.
stage="${RUNNER_TEMP:?missing Actions temporary directory}/chrono-mise"
mkdir -p -m 700 "$stage"
case "$(uname -s)-$(uname -m)" in
    Linux-x86_64) asset=linux-x64; digest=9c12c24f5eac6b6357e5265e2629166cc3005459037f5d747680a99e375ff2ab ;;
    Darwin-arm64) asset=macos-arm64; digest=87b2bd5a1b88a612ee8856df23499404b115870b5a8a8e008763c7cd51c8d412 ;;
    *) echo "Unsupported hosted platform" >&2; exit 1 ;;
esac
# Both active Ubuntu images run this check. Install the binutils release whose
# assembler and linker are declared in the Linux business configuration.
if [ "$asset" = linux-x64 ]; then
    uv_version=$(jq -er '.tools[] | select(.id == "uv") | .expected_version | split(" ")[1]' .chrono-harness/config-linux-x86_64.json)
    pipx install --force "uv==$uv_version"
    pipx environment --value PIPX_BIN_DIR >> "$GITHUB_PATH"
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
sh .chrono-harness/install-tools.sh
printf '%s\n' "$stage" >> "$GITHUB_PATH"
mise bin-paths >> "$GITHUB_PATH"
