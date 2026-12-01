"""Publish a fixed mise recipe in the component's own repository."""
import argparse
import base64
import json
import re
from pathlib import Path
import subprocess
import tempfile
import tomllib

PLATFORMS = {"linux-x64": "linux-x86_64", "macos-arm64": "macos-aarch64"}
LINUX_ARM64 = "linux-arm64"
LINUX_ARM64_SUFFIX = "linux-aarch64"
SUPPORTED_PLATFORMS = {**PLATFORMS, LINUX_ARM64: LINUX_ARM64_SUFFIX}


BRANCH = "component-actions/stable"
FILE = "mise.toml"


def api(path, data=None, optional=False):
    args = ["gh", "api", path]
    if data is not None:
        args.extend(["--method", "POST", "--input", "-"])
    result = subprocess.run(args, input=None if data is None else json.dumps(data),
                            text=True, capture_output=True, timeout=60)
    if result.returncode:
        if optional and "(HTTP 404)" in result.stderr:
            return None
        raise RuntimeError(f"GitHub rejected {path}: {result.stderr.strip()}")
    return json.loads(result.stdout)


def version_key(version):
    if not re.fullmatch(r"(?:0|[1-9][0-9]*)(?:\.(?:0|[1-9][0-9]*)){2}", version):
        raise ValueError("expected an exact stable release version")
    return tuple(map(int, version.split(".")))


def installed_pin(config, repository, binary):
    tool = config.get("tools", {}).get("http:" + binary, {})
    if tool.get("bin") != binary:
        raise ValueError("invalid component recipe")
    version_key(tool["version"])
    platforms = tool["platforms"]
    if not PLATFORMS.keys() <= platforms.keys() <= SUPPORTED_PLATFORMS.keys():
        raise ValueError("missing or unsupported platform in component recipe")
    for key, row in platforms.items():
        suffix = SUPPORTED_PLATFORMS[key]
        url = f"https://github.com/{repository}/releases/download/v{tool['version']}/{binary}-{suffix}"
        if row.get("url") != url or not re.fullmatch(r"sha256:[0-9a-f]{64}", row.get("checksum") or ""):
            raise ValueError(f"invalid release asset or digest for {key}")
    return tool


def resolve_release(repository, binary, tag, release, *, linux_arm64=False):
    if release["prerelease"] or release["html_url"] != f"https://github.com/{repository}/releases/tag/{tag}":
        raise ValueError("expected the public stable release from the component repository")
    with tempfile.TemporaryDirectory() as directory:
        page = Path(directory) / "release.json"
        page.write_text(json.dumps([release]))

        def resolve_with_linux(suffix):
            args = ["chrono-host-release", "resolve-install-v1", "--mise-tool", binary, repository, tag,
                    f"{binary}-{suffix}", f"{binary}-{PLATFORMS['macos-arm64']}", str(page)]
            result = subprocess.run(args, capture_output=True, text=True, timeout=30)
            if result.returncode:
                raise ValueError(result.stderr.strip() or f"release resolver rejected {binary}-{suffix}")
            return tomllib.loads(result.stdout)

        config = resolve_with_linux(PLATFORMS["linux-x64"])
        if linux_arm64:
            # The existing resolver has one Linux slot and validates its asset by exact name.
            arm64 = resolve_with_linux(LINUX_ARM64_SUFFIX)
            key = f"http:{binary}"
            verified = arm64["tools"][key]["platforms"]["linux-x64"]
            config["tools"][key]["platforms"][LINUX_ARM64] = verified
    tool = installed_pin(config, repository, binary)
    if tool["version"] != tag[1:]:
        raise ValueError("release resolver selected a different version")
    return tool


def render(tool, binary):
    section = f'tools."http:{binary}"'
    lines = [f"[{section}]", f'version = "{tool["version"]}"', f'bin = "{binary}"',
             f"[{section}.platforms]"]
    for key in SUPPORTED_PLATFORMS:
        if key not in tool["platforms"]:
            continue
        row = tool["platforms"][key]
        lines.append(f'{key} = {{ url = "{row["url"]}", checksum = "{row["checksum"]}" }}')
    return "\n".join(lines) + "\n"


def publish(repository, sha, tag, binary=None, companion=None, refresh_action=False):
    if not re.fullmatch(r"[\w.-]+/[\w.-]+", repository) or not re.fullmatch(r"[a-f0-9]{40}", sha):
        raise ValueError("expected a fixed repository and source commit")
    version = tag.removeprefix("v")
    if not tag.startswith("v"):
        raise ValueError("expected an exact stable release tag")
    version_key(version)
    base = f"repos/{repository}/"
    ref = api(base + "git/ref/tags/" + tag)["object"]
    if ref["sha"] != sha or ref["type"] != "commit":
        raise ValueError("release tag does not point to the requested source")
    if binary is None:
        config = api(base + f"contents/.chrono-harness/release.json?ref={sha}")
        plan = json.loads(base64.b64decode(config["content"]))
        if plan.get("kind") != "binary":
            raise ValueError("expected a binary release configuration")
        binary = plan["binary"]
    binaries = [binary] if companion is None else [binary, companion]
    if len(set(binaries)) != len(binaries) or any(
        not re.fullmatch(r"chrono-[a-z0-9]+(?:-[a-z0-9]+)*", name) for name in binaries
    ):
        raise ValueError("invalid registered component command")
    release = api(base + "releases/tags/" + tag)
    if release["draft"] or release["tag_name"] != tag:
        raise ValueError("expected the public release for the exact tag")
    asset_names = {asset["name"] for asset in release.get("assets", [])}
    linux_arm64 = all(f"{name}-{LINUX_ARM64_SUFFIX}" in asset_names for name in binaries)
    target = {
        name: resolve_release(repository, name, tag, release, linux_arm64=linux_arm64)
        for name in binaries
    }
    recipe = "\n".join(render(tool, name) for name, tool in target.items())
    action = Path(__file__).with_name("setup-component.yml").read_text().replace("COMPONENT_NAME", binary)

    current = api(base + "git/ref/heads/" + BRANCH, optional=True)
    parent = current["object"]["sha"] if current else None
    if parent:
        doc = api(base + f"contents/{FILE}?ref={parent}")
        previous_recipe_text = base64.b64decode(doc["content"]).decode()
        previous_recipe = tomllib.loads(previous_recipe_text)
        previous = {name: installed_pin(previous_recipe, repository, name) for name in binaries}
        previous_version = previous[binary]["version"]
        if version_key(previous_version) > version_key(version):
            return parent
        same_version = previous_version == version
        for name, published in previous.items():
            new_rows = target[name]["platforms"]
            old_rows = published["platforms"]
            missing = old_rows.keys() - new_rows.keys()
            if missing:
                raise ValueError(f"{name}: release is missing published platform {', '.join(sorted(missing))}")
            if same_version:
                existing = {**target[name], "platforms": {key: new_rows[key] for key in old_rows}}
                if published != existing:
                    raise ValueError(f"{name}: published digests changed for an existing version")
        if same_version:
            if not refresh_action:
                return parent
            if set(previous_recipe["tools"]) != {f"http:{name}" for name in binaries}:
                raise ValueError("published component set changed for an existing version")
            if previous == target:
                previous_action = api(base + f"contents/action.yml?ref={parent}")
                if base64.b64decode(previous_action["content"]).decode() == action:
                    return parent
                recipe = previous_recipe_text

    tree = api(base + "git/trees", {"tree": [
        {"path": FILE, "mode": "100644", "type": "blob", "content": recipe},
        {"path": "action.yml", "mode": "100644", "type": "blob", "content": action}
    ]})
    commit = api(base + "git/commits", {"message": f"Pin {binary} {tag}", "tree": tree["sha"],
                                        "parents": [parent] if parent else []})["sha"]
    if parent:
        # A non-fast-forward race fails and can be replayed against the winning recipe.
        subprocess.run(["gh", "api", "--method", "PATCH", base + "git/refs/heads/" + BRANCH,
                        "-f", "sha=" + commit, "-F", "force=false"], check=True,
                       stdout=subprocess.DEVNULL, timeout=60)
    else:
        api(base + "git/refs", {"ref": "refs/heads/" + BRANCH, "sha": commit})
    return commit


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repository", required=True)
    parser.add_argument("--source-sha", required=True)
    parser.add_argument("--tag", required=True)
    parser.add_argument(
        "--binary", help="command registered by a publisher that does not use a Copier release plan"
    )
    parser.add_argument("--companion", help="second command published as part of the same release")
    parser.add_argument("--refresh-action", action="store_true", help="refresh the current version's installation Action")
    args = parser.parse_args()
    print(publish(args.repository, args.source_sha, args.tag, args.binary, args.companion, args.refresh_action))
