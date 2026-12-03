"""Exercise the rendered installer against command-boundary fixtures."""
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import tomllib
from pathlib import Path
from unittest import TestCase

check = TestCase()

# The same Python program is the fake external command and its test driver.
# The shell under test sees the normal argv, stdin, output files and exit status.
NEXT = 'HTTP/2 200\r\nLink: <url>; rel="next"\r\n\r\n'
DONE = "HTTP/2 200\r\n\r\n"

def pinned_tools():
    return tomllib.loads(Path(".config/mise/conf.d/chrono-harness.toml").read_text())["tools"]


def external(name, args):
    state = Path(os.environ["INSTALL_FIXTURE"])
    with (state / "calls").open("a") as log:
        print(json.dumps([name, *args]), file=log)
    if name == "git":
        raise AssertionError("install must not read the consumer's Git branch")
    elif name == "realpath":
        check.assertEqual(args, [str(state / "mise")])
        print(state / "mock")
    elif name == "uname":
        print(({"-s": "Darwin", "-m": "arm64"} if os.environ.get("TEST_MAC") else {"-s": "Linux", "-m": "x86_64"})[args[0]])
    elif name == "curl":
        output = Path(args[args.index("-o") + 1])
        if "-D" not in args:
            url = args[args.index("--location") + 1]
            check.assertTrue(url.endswith("?request=" + output.parent.name))
            if os.environ.get("FAULT") == "seed-bytes":
                output.write_bytes(b"expired redirect")
            else:
                shutil.copyfile(state / "mock", output)
        else:
            check.assertFalse(output.is_relative_to(Path.cwd()))
            check.assertTrue(args[-1].startswith(f"https://api.github.com/repos/chrono-harness/{output.parent.name}/releases?"))
            if os.environ.get("FAULT") == "api":
                return 22
            number = args[-1].rsplit("=", 1)[1]
            last = int(os.environ.get("LAST_PAGE", "2"))
            check.assertTrue(1 <= int(number) <= last)
            headers = Path(args[args.index("-D") + 1])
            if os.environ.get("FAULT") != "no-headers":
                raw = NEXT if int(number) < last else DONE
                if os.environ.get("FAULT") == "truncated":
                    raw = "HTTP/2 200\r\n"
                headers.write_bytes(raw.encode())
            output.write_text(number)
    elif name in ("mv", "rm"):
        target = Path(args[-1])
        if args[:2] == ["-rf", "--"]:
            check.assertTrue(target.name.startswith((".chrono-install.", "chrono-install.")))
            shutil.rmtree(target)
        else:
            selection = Path.cwd() / ".chrono-harness/state/tool-selection"
            legacy = Path.cwd() / ".config/mise/conf.d/zz-chrono-harness-resolved.toml"
            check.assertEqual(args[0], "-f")
            if name == "mv":
                check.assertTrue(len(args) == 3 and ((target == selection and Path(args[1]).name == "versions.toml")
                    or (target == legacy and Path(args[1]).name == "mise.toml")))
            else:
                check.assertTrue(len(args) == 2 and target in (selection / "versions.toml", legacy))
            if os.environ.get("FAULT") == name:
                return 17
            if name == "mv":
                Path(args[1]).replace(legacy if target == legacy else selection / "versions.toml")
            else:
                target.unlink(missing_ok=True)
    elif name == "sha256sum":
        data = sys.stdin.buffer.read()
        digest = os.environ["SEED_DIGEST"] if data == (state / "mock").read_bytes() else hashlib.sha256(data).hexdigest()
        print(digest, "-")
    elif name == "chrono-host-release":
        if args[:2] == ["resolve-install-v1", "--page-state"]:
            check.assertEqual(len(args), 3)
            path = Path(args[2])
            if not path.is_file():
                return 2
            states = {NEXT.encode(): "next", DONE.encode(): "done"}
            if path.read_bytes() not in states:
                return 2
            print("unknown" if os.environ.get("FAULT") == "page-state" else states[path.read_bytes()])
            return 0
        operation, flag, command, repo, selector, linux, mac, *pages = args
        check.assertEqual((operation, flag), ("resolve-install-v1", "--fresh-mise-tool"))
        pin_url = pinned_tools()[f"http:{command}"]["platforms"]["linux-x64"]["url"]
        check.assertEqual(repo, pin_url.removeprefix("https://github.com/").split("/releases/")[0])
        check.assertEqual((linux, mac), (command + "-linux-x86_64", command + "-macos-aarch64"))
        last = int(os.environ.get("LAST_PAGE", "2"))
        if os.environ.get("FAULT") in ("no-headers", "truncated"):
            # A partial array is valid release JSON; the resolver cannot detect the missing page.
            last = 1
        check.assertEqual([Path(p).read_text() for p in pages], [str(i) for i in range(1, last + 1)])
        if os.environ.get("FAULT") == "selection":
            return 2
        if selector == "preview":
            version = os.environ["PREVIEW"]
        elif selector == "stable":
            version = os.environ.get("STABLE", "1.0.0")
        else:
            check.assertTrue(re.fullmatch(r"v\d+\.\d+\.\d+(?:-[A-Za-z0-9.-]+)?", selector))
            version = selector[1:]
        print(f'[tools."http:{command}"]\nversion="{version}"\nbin="{command}"')
        print(f'[tools."http:{command}".platforms]')
        for platform, asset in (("linux-x64", linux), ("macos-arm64", mac)):
            payload = f"{command}@{version}" + ("-mac" if platform == "macos-arm64" else "")
            digest = hashlib.sha256(payload.encode()).hexdigest()
            print(f'{platform} = {{url="https://github.com/{repo}/releases/download/v{version}/{asset}",checksum="sha256:{digest}"}}')
    elif name == "jq":
        document = json.loads(Path(args[-1]).read_text())
        if args[:3] == ["-er", "--arg", "platform"]:
            check.assertEqual(len(args), 6)
            check.assertEqual(args[3], "macos-aarch64" if os.environ.get("TEST_MAC") else "linux-x86_64")
            check.assertEqual(args[-1], ".chrono-harness/config.json")
            if document.get("schema") == "chrono-git-configs/v1":
                selected = document["platforms"].get(args[3])
                if not isinstance(selected, str) or not selected or any(ord(c) < 32 or ord(c) == 127 for c in selected):
                    return 5
                print(selected)
            elif str(document.get("schema", "")).startswith("chrono-git-configs/"):
                return 5
            else:
                print(args[-1])
        else:
            check.assertEqual(args[:2], ["-er", '.tools[].program | select(startswith(".chrono-harness/bin/"))'])
            check.assertEqual(len(args), 3)
            for tool in document["tools"]:
                if tool["program"].startswith(".chrono-harness/bin/"):
                    print(tool["program"])
    elif name == "mise":
        if args == ["settings", "get", "disable_tools"]:
            print(os.environ.get("DISABLED", "[]"))
        elif args[:1] == ["which"]:
            check.assertEqual(len(args), 2)
            payload = state / "ambient tools" / args[1]
            payload.write_text("unverified ambient bytes")
            print(payload)
        elif args[:3] == ["config", "get", "--file"]:
            config = tomllib.loads(Path(args[3]).read_text())
            tool, field = re.fullmatch(r'tools\."(http:[a-z-]+)"\.(.+)', args[4]).groups()
            value = config["tools"][tool]
            for key in field.split("."):
                value = value[key]
            print(value)
        else:
            check.assertEqual(args[0], "-C")
            if args[2] == "install":
                if os.environ.get("FAULT") == "install":
                    return 9
            else:
                check.assertEqual(args[2], "which")
                command = args[3]
                tool = f"http:{command}"
                staged = tomllib.loads((Path(args[1]) / "mise.toml").read_text()).get("tools", {})
                version = (staged.get(tool) or pinned_tools()[tool])["version"]
                payload = Path(os.environ["MISE_DATA_DIR"]) / "installs" / f"http-{command}" / version / command
                payload.parent.mkdir(parents=True, exist_ok=True)
                content = f"{command}@{version}" + ("-mac" if os.environ.get("TEST_MAC") else "")
                payload.write_text("wrong bytes" if os.environ.get("FAULT") == "cache" else content)
                print(payload)
    else:
        raise AssertionError(name)
    return 0


def check_bindings(host, state, data_dir, calls, verified, *, mac=False):
    config = json.loads((host / ".chrono-harness/config.json").read_text())
    if config.get("schema") == "chrono-git-configs/v1":
        key = "macos-aarch64" if mac else "linux-x86_64"
        config = json.loads((host / config["platforms"][key]).read_text())
    programs = [Path(tool["program"]) for tool in config["tools"]
                if tool["program"].startswith(".chrono-harness/bin/")]
    check.assertTrue(programs)
    ambient = []
    for program in programs:
        name = program.name
        if name == "mise":
            target = state / "mock"
            content = target.read_bytes()
        elif name in verified:
            version = verified[name]
            target = data_dir / "installs" / f"http-{name}" / version / name
            content = (f"{name}@{version}" + ("-mac" if mac else "")).encode()
        else:
            target = state / "ambient tools" / name
            content = b"unverified ambient bytes"
            ambient.append(["mise", "which", name])
        check.assertEqual((host / program).readlink(), target)
        check.assertEqual((host / program).read_bytes(), content)
    check.assertEqual([call for call in calls if call[:2] == ["mise", "which"]], ambient)


def exercise(host, state, *, pinned, self_host=False, registered=False):
    mock = state / "mock"
    mock.write_text("#!" + sys.executable + "\n" + Path(__file__).read_text())
    mock.chmod(0o700)
    for name in ("git", "uname", "curl", "sha256sum", "mise", "jq", "mv", "rm", "realpath"):
        (state / name).symlink_to(mock.name)
    data_dir = state / "mise data\nwith newline"
    (state / "ambient tools").mkdir()
    installer = host / ".chrono-harness/install-tools.sh"
    seed = re.search(r'select_platform "\$\(uname -s\)-\$\(uname -m\)" ([a-f0-9]{64}) ([a-f0-9]{64})', installer.read_text())
    env = dict(PATH=str(state) + os.pathsep + os.defpath, INSTALL_FIXTURE=str(state), SEED_DIGEST=seed[1],
               PREVIEW="1.0.0-alpha.1", MISE_DATA_DIR=str(data_dir))
    receipt = host / ".chrono-harness/state/tool-selection/versions.toml"
    receipt.parent.mkdir(parents=True)
    check.assertTrue(not receipt.is_symlink() and not receipt.exists())

    def run(status=0, *, diagnostic=None, **options):
        (state / "calls").write_text("")
        result = subprocess.run(["/bin/sh", str(installer)], cwd=host, env={**env, **options},
                                capture_output=True, text=True)
        check.assertEqual(result.returncode, status, result.stderr)
        if diagnostic is not None:
            check.assertEqual(result.stderr, diagnostic + "\n")
        check.assertFalse(list((host / ".config/mise/conf.d").glob(".chrono-install.*")))
        return [json.loads(line) for line in (state / "calls").read_text().splitlines()]

    def versions():
        tools = tomllib.loads(receipt.read_text()) if receipt.exists() else {}
        return {"http:" + name: values[0] for name, values in tools.items()}

    if self_host:
        selector = json.loads((host / ".chrono-harness/config.json").read_text())
        bound = Path(".chrono-harness/bin/chrono-test-git")
        for path in selector["platforms"].values():
            config_path = host / path
            config = json.loads(config_path.read_text())
            config["tools"].append({"program": str(bound)})
            config_path.write_text(json.dumps(config))
        source = host / ".config/mise/conf.d/chrono-harness.toml"
        resolved = source.with_name("zz-chrono-harness-resolved.toml")
        commands = [key for key in tomllib.loads(source.read_text())["tools"] if key.startswith("http:chrono-")]
        tool = "http:chrono-test-git"
        env["DISABLED"] = json.dumps([key for key in commands if key != tool])
        message = "Expected a regular installation selection: " + str(resolved)
        resolved.mkdir()
        calls = run(1, diagnostic=message, CHRONO_TOOL_CHANNEL="preview")
        check.assertTrue(resolved.is_dir() and not any(call[0] in ("curl", "mv") for call in calls))
        resolved.rmdir()
        resolved.symlink_to(state / "uncreated")
        calls = run(1, diagnostic=message, CHRONO_TOOL_CHANNEL="preview")
        check.assertTrue(resolved.is_symlink() and not resolved.exists())
        check.assertFalse(any(call[0] in ("curl", "mv") for call in calls))
        resolved.unlink()
        calls = run(CHRONO_TOOL_CHANNEL="v2.4.1", TEST_MAC="1", SEED_DIGEST=seed[2])
        check_bindings(host, state, data_dir, calls, {"chrono-test-git": "2.4.1"}, mac=True)
        initial = resolved.read_bytes()
        selected = tomllib.loads(initial.decode())["tools"][tool]
        check.assertEqual(selected["version"], "2.4.1")
        for platform, payload in [("macos-arm64", b"chrono-test-git@2.4.1-mac"), ("linux-x64", b"chrono-test-git@2.4.1")]:
            check.assertEqual(selected["platforms"][platform]["checksum"], "sha256:" + hashlib.sha256(payload).hexdigest())
        for fault, status in [("page-state", 1), ("cache", 1), ("install", 9), ("mv", 17)]:
            run(status, CHRONO_TOOL_CHANNEL="preview", FAULT=fault)
            check.assertEqual(resolved.read_bytes(), initial)
        run(CHRONO_TOOL_CHANNEL="stable")
        check.assertEqual(tomllib.loads(resolved.read_text())["tools"][tool]["version"], "1.0.0")
        calls = run(DISABLED=json.dumps(commands), CHRONO_TOOL_CHANNEL="preview")
        check.assertTrue(not resolved.exists() and not any(call[0] == "curl" for call in calls))
        check_bindings(host, state, data_dir, calls, {})
        return

    state_dir = receipt.parent.parent
    legacy = host / ".config/mise/conf.d/zz-chrono-harness-resolved.toml"
    # Reject simultaneous invalid targets in the original order, without downloading.
    receipt.parent.rmdir()
    state_dir.rmdir()
    state_dir.symlink_to(state / "uncreated")
    legacy.mkdir()
    directory_error = "Expected an installation state directory: "
    file_error = "Expected a regular installation selection: "
    def reject(diagnostic):
        calls = run(1, diagnostic=diagnostic, CHRONO_TOOL_CHANNEL="stable")
        check.assertFalse(any(call[0] in ("curl", "chrono-host-release") for call in calls))

    reject(directory_error + str(state_dir))
    check.assertTrue(state_dir.is_symlink() and not state_dir.exists())
    state_dir.unlink()
    receipt.parent.mkdir(parents=True)
    receipt.symlink_to(state / "uncreated")
    reject(file_error + str(legacy))
    check.assertTrue(legacy.is_dir() and receipt.is_symlink())
    legacy.rmdir()
    reject(file_error + str(receipt))
    receipt.unlink()

    # A directory is a destination operand to mv. Reject it before staging or publishing.
    receipt.mkdir()
    neighbor = receipt / "source"
    neighbor.write_bytes(b"preserve this file")
    calls = run(1, CHRONO_TOOL_CHANNEL="preview")
    check.assertTrue(neighbor.read_bytes() == b"preserve this file" and list(receipt.iterdir()) == [neighbor])
    check.assertFalse(any(call[0] == "curl" for call in calls))
    neighbor.unlink()
    receipt.rmdir()
    receipt.symlink_to(state / "uncreated")
    calls = run(1, CHRONO_TOOL_CHANNEL="stable")
    check.assertTrue(receipt.is_symlink() and not (state / "uncreated").exists())
    check.assertFalse(any(call[0] == "curl" for call in calls))
    receipt.unlink()

    for filename in ("source.swift", "versions.toml.copy", ".hidden"):
        neighbor = receipt.with_name(filename)
        neighbor.write_bytes(b"keep")
        calls = run(1, CHRONO_TOOL_CHANNEL="stable")
        check.assertTrue(neighbor.read_bytes() == b"keep" and not any(row[0] == "curl" for row in calls))
        neighbor.unlink()

    if pinned:
        base = host / ".config/mise/conf.d/chrono-harness.toml"
        selection = base.read_text()
        pins = {name.removeprefix("http:"): config for name, config in tomllib.loads(selection)["tools"].items()
                if name.startswith("http:chrono-")}
        for command, config in pins.items():
            digest = hashlib.sha256(f"{command}@{config['version']}".encode()).hexdigest()
            selection = selection.replace(config["platforms"]["linux-x64"]["checksum"], "sha256:" + digest)
        base.write_text(selection)
        if registered:
            pinned_versions = {command: config["version"] for command, config in pins.items()}
            calls = run(1, FAULT="cache")
            check.assertFalse((host / ".chrono-harness/bin").exists())
            check.assertFalse(any(call[:2] == ["mise", "which"] for call in calls))
            calls = run()
            check.assertTrue(not receipt.exists() and not any(call[0] == "curl" for call in calls))
            staged = {call[4] for call in calls if call[:2] == ["mise", "-C"] and call[3] == "which"}
            check.assertEqual(staged, pins.keys())
            check_bindings(host, state, data_dir, calls, pinned_versions)

            calls = run(CHRONO_TOOL_CHANNEL="preview")
            preview_versions = dict.fromkeys(pins, env["PREVIEW"])
            check.assertEqual(versions(), {f"http:{name}": version for name, version in preview_versions.items()})
            check_bindings(host, state, data_dir, calls, preview_versions)
            calls = run()
            check.assertTrue(not receipt.exists() and not any(call[0] == "curl" for call in calls))
            check_bindings(host, state, data_dir, calls, pinned_versions)

            registry = host / ".chrono-harness/config.json"
            original = registry.read_bytes()
            paths = {"linux-x86_64": ".chrono-harness/selected-linux.json",
                     "macos-aarch64": ".chrono-harness/selected-mac.json"}
            selector = {"schema": "chrono-git-configs/v1", "platforms": paths}
            for key, name in (("linux-x86_64", "linux-only"), ("macos-aarch64", "mac-only")):
                (host / paths[key]).write_text(json.dumps({"tools": [{"program": ".chrono-harness/bin/" + name}]}))
            registry.write_text(json.dumps(selector))
            calls = run()
            check_bindings(host, state, data_dir, calls, {})
            check.assertFalse((host / ".chrono-harness/bin/mac-only").exists())
            calls = run(CHRONO_TOOL_CHANNEL="preview", TEST_MAC="1", SEED_DIGEST=seed[2])
            check_bindings(host, state, data_dir, calls, {}, mac=True)

            old_selection = receipt.read_bytes()
            for selected, status in ((None, 5), ("../outside.json", 1), ("/outside.json", 1),
                                     (".chrono-harness/unknown.json", 1)):
                paths["linux-x86_64"] = selected
                registry.write_text(json.dumps(selector))
                calls = run(status)
                check.assertFalse(any(row[0] == "mise" for row in calls))
                check.assertEqual(receipt.read_bytes(), old_selection)
            link = host / ".chrono-harness/selector-link"
            link.symlink_to(state, target_is_directory=True)
            paths["linux-x86_64"] = ".chrono-harness/selector-link/foreign.json"
            registry.write_text(json.dumps(selector))
            run(1, diagnostic="Symbolic link in host config path: .chrono-harness/selector-link")
            link.unlink()
            registry.write_bytes(original)
            fallback = "chrono-judge-ci"
            check.assertIn(fallback, pinned_versions)
            calls = run(DISABLED=json.dumps([f"http:{fallback}"]))
            del pinned_versions[fallback]
            check_bindings(host, state, data_dir, calls, pinned_versions)
            return
        calls = run()
        check.assertTrue(not receipt.exists() and not any(c[0] == "curl" for c in calls))
        exact = ["mise", "-C"]
        requested = ["%s@%s" % (tool, cfg["version"]) for tool, cfg in tomllib.loads(selection)["tools"].items()]
        check.assertEqual([a[4:] for a in calls if a[:2] == exact and a[3] == "install"], [requested, []])
        run(CHRONO_TOOL_CHANNEL="stable")
        check.assertEqual(set(versions().values()), {"1.0.0"})
        before = receipt.read_bytes()
        run(9, FAULT="install")
        check.assertEqual(receipt.read_bytes(), before)
        calls = run(17, FAULT="rm")
        check.assertTrue(receipt.read_bytes() == before and not any(c[0] in ("curl", "chrono-host-release") for c in calls))
        calls = run()
        check.assertTrue(not receipt.exists() and not any(c[0] == "curl" for c in calls))
        check.assertEqual(base.read_text(), selection)
        return

    legacy.write_bytes(b"# previous installation\n")
    for fault, status in (("no-headers", 2), ("truncated", 2), ("mv", 17)):
        run(status, FAULT=fault)
        check.assertTrue(not receipt.exists() and legacy.read_bytes() == b"# previous installation\n")
    rejected = run(1, FAULT="seed-bytes")
    check.assertFalse(any(c[0] == "chrono-host-release" for c in rejected))
    check.assertTrue(not receipt.exists() and legacy.read_bytes() == b"# previous installation\n")
    # Use an Action recipe for one floating tool while resolving the other.
    fixed_pins = state / "action recipes.toml"
    command = "chrono-test-git-profile"
    version = "8.3.1"
    recipe = [f'[tools."http:{command}"]', f'version = "{version}"',
              f'[tools."http:{command}".platforms]']
    for platform, suffix in (("linux-x64", ""), ("macos-arm64", "-mac")):
        digest = hashlib.sha256(f"{command}@{version}{suffix}".encode()).hexdigest()
        recipe.append(f'{platform} = {{checksum = "sha256:{digest}"}}')
    fixed_pins.write_text("\n".join(recipe) + "\n")
    calls = run(CHRONO_CI_FIXED_PINS=str(fixed_pins))
    check.assertEqual(versions(), {"http:chrono-test-git": "1.2.3", "http:" + command: version})
    resolved_tools = [call[3] for call in calls if call[:3] == [
        "chrono-host-release", "resolve-install-v1", "--fresh-mise-tool"]]
    check.assertEqual(resolved_tools, ["chrono-test-git"])
    calls = run(CHRONO_CI_FIXED_PINS=str(fixed_pins), CHRONO_TOOL_CHANNEL="stable")
    check.assertEqual(set(versions().values()), {"1.0.0"})
    check.assertTrue(any(call[0] == "curl" for call in calls))
    calls = run(CHRONO_CI_FIXED_PINS=str(fixed_pins), DISABLED=json.dumps(["http:" + command]))
    check.assertEqual(versions(), {"http:chrono-test-git": "1.2.3"})
    check.assertTrue(any(call[0] == "curl" for call in calls))
    legacy.write_bytes(b"# previous installation\n")
    first = run(LAST_PAGE="10")
    def seed_url(calls):
        call, = [c for c in calls if c[0] == "curl" and "-D" not in c]
        return call[call.index("--location") + 1]
    check.assertTrue(seed_url(rejected) != seed_url(first))
    check.assertFalse(legacy.exists())
    check.assertEqual(len([c for c in first if c[0] == "curl" and "-D" in c]), 10)
    primary = "http:chrono-test-git"
    profile = "http:chrono-test-git-profile"
    check.assertEqual(versions(), {primary: "1.2.3", profile: "1.0.0-alpha.1"})
    check.assertEqual([a[4:] for a in first if a[0] == "mise" and a[3:4] == ["install"]], [
        [primary + "@1.2.3", profile + "@1.0.0-alpha.1"], []
    ])
    # The repository pin survives new releases. Explicit installation choices override it.
    run(PREVIEW="1.0.0-alpha.2")
    check.assertEqual(versions(), {primary: "1.2.3", profile: "1.0.0-alpha.2"})
    for branch, selector, expected in (
        ("main", "preview", "1.0.0-alpha.1"),
        ("dev", "stable", "1.0.0"),
        ("personal/experiment", "v2.4.1", "2.4.1"),
        ("", "preview", "1.0.0-alpha.1"),
        ("", "v2.4.1-rc.2", "2.4.1-rc.2"),
    ):
        context = dict(GITHUB_ACTIONS="true", GITHUB_SHA="detached-sha",
                       GITHUB_EVENT_NAME="pull_request", GITHUB_HEAD_REF=branch,
                       GITHUB_BASE_REF="main", GITHUB_REF="refs/tags/detached")
        calls = run(CHRONO_TOOL_CHANNEL=selector, **context)
        check.assertFalse(any(call[0] == "git" for call in calls))
        check.assertEqual(versions(), {primary: expected, profile: expected})
    run(CHRONO_TOOL_CHANNEL="stable", STABLE="1.1.0")
    check.assertEqual(set(versions().values()), {"1.1.0"})
    run(CHRONO_TOOL_CHANNEL="v2.4.1", PREVIEW="9.0.0-alpha.2", STABLE="9.0.0")
    check.assertEqual(set(versions().values()), {"2.4.1"})
    run(CHRONO_TOOL_CHANNEL="v2.4.1", TEST_MAC="1", SEED_DIGEST=seed[2])
    both = tomllib.loads(receipt.read_text())["chrono-test-git"]
    check.assertEqual(both, ["2.4.1", "sha256:" + hashlib.sha256(b"chrono-test-git@2.4.1").hexdigest(),
                    "sha256:" + hashlib.sha256(b"chrono-test-git@2.4.1-mac").hexdigest()])
    before = receipt.read_bytes()
    extra = receipt.with_name("..dangling")
    extra.symlink_to(state / "uncreated")
    reject("Unexpected installation data entry: " + str(extra))
    check.assertTrue(extra.is_symlink() and not extra.exists() and receipt.read_bytes() == before)
    extra.unlink()
    for invalid in ("", "all", "development", "v1;cmd", "v1.2", "v1.2.3\nbad"):
        calls = run(1, CHRONO_TOOL_CHANNEL=invalid)
        check.assertFalse(any(c[0] == "curl" for c in calls))
        check.assertEqual(receipt.read_bytes(), before)
    for fault, status in (("api", 22), ("selection", 2), ("no-headers", 2), ("truncated", 2), ("mv", 17), ("cache", 1), ("install", 9)):
        run(status, FAULT=fault)
        check.assertEqual(receipt.read_bytes(), before)
    run(DISABLED='["http:chrono-test-git"]')
    check.assertEqual(set(versions()), {"http:chrono-test-git-profile"})
    calls = run(DISABLED='["http:chrono-test-git","http:chrono-test-git-profile"]')
    check.assertTrue(not versions() and not any(c[0] in ("curl", "chrono-host-release") for c in calls))


if __name__ == "__main__":
    command = Path(sys.argv[0]).name
    if command != "test_install.py":
        raise SystemExit(external(command, sys.argv[1:]))
    for host, pinned in ((sys.argv[1], False), (sys.argv[2], True)):
        with tempfile.TemporaryDirectory() as work:
            exercise(Path(host).resolve(), Path(work), pinned=pinned)

    with tempfile.TemporaryDirectory() as work:
        exercise(Path(sys.argv[3]).resolve(), Path(work), pinned=True, registered=True)

    with tempfile.TemporaryDirectory() as work:
        area = Path(work).resolve()
        host = area / "copier"
        for rel in (
            ".chrono-harness/install-tools.sh",
            ".chrono-harness/config.json",
            *json.loads(Path(".chrono-harness/config.json").read_text())["platforms"].values(),
            ".chrono-harness/install-policy.sh",
            ".chrono-harness/install-target.sh",
            ".config/mise/conf.d/chrono-harness.toml",
        ):
            (host / rel).parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(Path.cwd() / rel, host / rel)
        exercise(host, area, pinned=False, self_host=True)
