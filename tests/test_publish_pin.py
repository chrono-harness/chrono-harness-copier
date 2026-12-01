import base64
import json
from pathlib import Path
import subprocess
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / ".github/release"))
import publish_pin as pin


REPO = "org/chrono-tool"
SRC = "f" * 40
REF = "a" * 40
NEW = "b" * 40
TAG = "v1.2.1"


def tool(version, binary="chrono-tool", linux_arm64=False):
    suffixes = dict(pin.PLATFORMS)
    if linux_arm64:
        suffixes["linux-arm64"] = "linux-aarch64"
    platforms = {k: {"url": f"https://github.com/{REPO}/releases/download/v{version}/{binary}-{suffix}",
                     "checksum": "sha256:" + "d" * 64} for k, suffix in suffixes.items()}
    return {"version": version, "bin": binary, "platforms": platforms}


class PublishTests(unittest.TestCase):
    old = None
    configured = True
    companion = None
    old_action = None
    release_assets = ()
    linux_arm64 = False
    expected_recipe = None

    def fake(self, argv, **kw):
        path = next(x for x in argv if x.startswith("repos/")).removeprefix("repos/" + REPO + "/")
        data = json.loads(kw["input"]) if kw.get("input") else None
        if path == "git/ref/tags/" + TAG:
            obj = {"object": {"sha": SRC, "type": "commit"}}
        elif path.startswith("contents/.chrono-harness/release.json?ref=" + SRC):
            self.assertTrue(self.configured, "standalone publisher does not require a Copier manifest")
            obj = {"content": base64.b64encode(b'{"kind":"binary","binary":"chrono-tool"}').decode()}
        elif path == "releases/tags/" + TAG:
            obj = {"draft": False, "tag_name": TAG,
                   "assets": [{"name": name} for name in self.release_assets]}
        elif path.startswith("git/ref/heads/"):
            if self.old is None:
                return subprocess.CompletedProcess(argv, 1, "", "Not Found (HTTP 404)")
            obj = {"object": {"sha": REF}}
        elif path.startswith("contents/mise.toml?ref=" + REF):
            obj = {"content": base64.b64encode(self.old.encode()).decode()}
        elif path == "contents/action.yml?ref=" + REF:
            self.assertIsNotNone(self.old_action)
            obj = {"content": base64.b64encode(self.old_action.encode()).decode()}
        elif path == "git/trees":
            recipe = pin.render(tool("1.2.1"), "chrono-tool")
            if self.companion:
                recipe += "\n" + pin.render(tool("1.2.1", self.companion), self.companion)
            if self.old_action is not None:
                recipe = self.old
            if self.expected_recipe is not None:
                recipe = self.expected_recipe
            self.assertEqual(data["tree"][0]["content"], recipe)
            obj = {"sha": NEW}
        elif path == "git/commits":
            self.assertEqual(data["parents"], [REF] if self.old else [])
            obj = {"sha": NEW}
        elif path == "git/refs":
            self.writes.append(path)
            self.assertEqual(data, {"ref": "refs/heads/component-actions/stable", "sha": NEW})
            obj = {}
        elif path == "git/refs/heads/component-actions/stable":
            self.writes.append(path)
            self.assertIn("force=false", argv)
            obj = {}
        else:
            self.fail(path)
        return subprocess.CompletedProcess(argv, 0, json.dumps(obj), "")

    def run_publish(self, **options):
        self.writes = []
        def resolve(_, name, __, ___, linux_arm64=False):
            self.assertEqual(linux_arm64, self.linux_arm64)
            return tool("1.2.1", name, linux_arm64)
        with patch.object(pin.subprocess, "run", side_effect=self.fake), patch.object(
            pin, "resolve_release", side_effect=resolve
        ):
            return pin.publish(REPO, SRC, TAG, **options)

    def test_initial_and_fast_forward(self):
        self.assertEqual(self.run_publish(), NEW)
        self.assertEqual(self.writes, ["git/refs"])
        self.old = pin.render(tool("1.2.0"), "chrono-tool")
        self.assertEqual(self.run_publish(), NEW)
        self.assertEqual(self.writes, ["git/refs/heads/component-actions/stable"])

    def test_standalone_publisher_registers_binary_at_the_call_site(self):
        self.configured = False
        self.assertEqual(self.run_publish(binary="chrono-tool"), NEW)
        self.assertEqual(self.writes, ["git/refs"])
        with self.assertRaisesRegex(ValueError, "invalid registered component command"):
            self.run_publish(binary="../chrono-tool")

    def test_companion_commits_both_recipes_in_one_update(self):
        self.companion = "chrono-tool-profile"
        self.assertEqual(self.run_publish(companion=self.companion), NEW)
        self.assertEqual(self.writes, ["git/refs"])
        with self.assertRaisesRegex(ValueError, "invalid registered component command"):
            self.run_publish(companion="chrono-tool")
        self.assertEqual(self.writes, [])

    def test_missing_companion_assets_leave_the_ref_untouched(self):
        def resolve(_, name, __, ___, linux_arm64=False):
            if name == "chrono-tool-profile":
                raise ValueError("missing macOS companion asset")
            return tool("1.2.1", name)

        self.writes = []
        with patch.object(pin.subprocess, "run", side_effect=self.fake), patch.object(
            pin, "resolve_release", side_effect=resolve
        ), self.assertRaisesRegex(ValueError, "missing macOS companion asset"):
            pin.publish(REPO, SRC, TAG, companion="chrono-tool-profile")
        self.assertEqual(self.writes, [])

    def test_resolve_requires_matching_stable_release_and_both_digests(self):
        release = {"prerelease": False, "html_url": f"https://github.com/{REPO}/releases/tag/{TAG}"}
        def resolve(args, **kwargs):
            self.assertEqual(args[:-1], ["chrono-host-release", "resolve-install-v1", "--mise-tool",
                                         "chrono-tool", REPO, TAG, "chrono-tool-linux-x86_64",
                                         "chrono-tool-macos-aarch64"])
            self.assertEqual(json.loads(Path(args[-1]).read_text()), [release])
            return subprocess.CompletedProcess(args, 0, pin.render(tool("1.2.1"), "chrono-tool"), "")
        with patch.object(pin.subprocess, "run", side_effect=resolve):
            self.assertEqual(pin.resolve_release(REPO, "chrono-tool", TAG, release), tool("1.2.1"))
        with self.assertRaisesRegex(ValueError, "public stable"):
            pin.resolve_release(REPO, "chrono-tool", TAG, {**release, "prerelease": True})
        for key in pin.PLATFORMS:
            broken = tool("1.2.1")
            del broken["platforms"][key]["checksum"]
            with self.assertRaisesRegex(ValueError, "digest"):
                pin.installed_pin({"tools": {"http:chrono-tool": broken}}, REPO, "chrono-tool")

    def test_replay_and_late_release(self):
        for version in ("1.2.1", "1.2.2"):
            self.old = pin.render(tool(version), "chrono-tool")
            self.assertEqual(self.run_publish(), REF)
            self.assertEqual(self.writes, [])

    def test_refuse_changed_digest_on_existing_version(self):
        self.old = pin.render(tool("1.2.1"), "chrono-tool").replace("d" * 64, "e" * 64)
        with self.assertRaisesRegex(ValueError, "digests changed"):
            self.run_publish(refresh_action=True)
        self.assertEqual(self.writes, [])

    def test_refresh_publishes_changed_action_with_exact_existing_recipe_and_replays(self):
        self.old = "# Original fixed recipe\n" + pin.render(tool("1.2.1"), "chrono-tool")
        self.old_action = "old Action"
        self.assertEqual(self.run_publish(refresh_action=True), NEW)
        self.assertEqual(self.writes, ["git/refs/heads/component-actions/stable"])
        source = Path(pin.__file__).with_name("setup-component.yml")
        self.old_action = source.read_text().replace("COMPONENT_NAME", "chrono-tool")
        self.assertEqual(self.run_publish(refresh_action=True), REF)
        self.assertEqual(self.writes, [])
        self.old += "\n" + pin.render(tool("1.2.1", "chrono-tool-profile"), "chrono-tool-profile")
        with self.assertRaisesRegex(ValueError, "component set changed"):
            self.run_publish(refresh_action=True)
        self.assertEqual(self.writes, [])
        self.old = pin.render(tool("1.2.2"), "chrono-tool")
        self.assertEqual(self.run_publish(refresh_action=True), REF)
        self.assertEqual(self.writes, [])


    def test_same_release_can_add_arm64_without_changing_published_rows(self):
        self.release_assets = ("chrono-tool-linux-aarch64",)
        self.linux_arm64 = True
        self.old = pin.render(tool("1.2.1"), "chrono-tool")
        self.expected_recipe = self.old + (
            'linux-arm64 = { url = "https://github.com/org/chrono-tool/releases/download/v1.2.1/'
            'chrono-tool-linux-aarch64", checksum = "sha256:' + "d" * 64 + '" }\n'
        )
        self.assertEqual(self.run_publish(), REF)
        self.assertEqual(self.writes, [])
        source = Path(pin.__file__).with_name("setup-component.yml")
        self.old_action = source.read_text().replace("COMPONENT_NAME", "chrono-tool")
        self.assertEqual(self.run_publish(refresh_action=True), NEW)
        self.assertEqual(self.writes, ["git/refs/heads/component-actions/stable"])
        self.old = self.expected_recipe
        self.assertEqual(self.run_publish(refresh_action=True), REF)
        self.assertEqual(self.writes, [])
        self.old = self.old.replace("d" * 64, "e" * 64, 1)
        with self.assertRaisesRegex(ValueError, "digests changed"):
            self.run_publish(refresh_action=True)
        self.assertEqual(self.writes, [])

    def test_arm64_cannot_disappear_from_the_current_or_next_release(self):
        for version in ("1.2.1", "1.2.0"):
            self.old = pin.render(tool(version, linux_arm64=True), "chrono-tool")
            with self.assertRaisesRegex(ValueError, "missing published platform.*linux-arm64"):
                self.run_publish(refresh_action=True)
            self.assertEqual(self.writes, [])

    def test_companion_requires_arm64_for_both_commands(self):
        self.companion = "chrono-tool-profile"
        self.release_assets = ("chrono-tool-linux-aarch64",)
        self.assertEqual(self.run_publish(companion=self.companion), NEW)
        self.release_assets += ("chrono-tool-profile-linux-aarch64",)
        self.linux_arm64 = True
        self.expected_recipe = (
            pin.render(tool("1.2.1", linux_arm64=True), "chrono-tool") + "\n"
            + pin.render(tool("1.2.1", self.companion, linux_arm64=True), self.companion)
        )
        self.assertEqual(self.run_publish(companion=self.companion), NEW)
        self.assertEqual(self.writes, ["git/refs"])

    def test_arm64_uses_the_existing_release_resolver(self):
        release = {"prerelease": False, "html_url": f"https://github.com/{REPO}/releases/tag/{TAG}"}
        def resolve(args, **kwargs):
            linux = args[-3]
            self.assertEqual(args[:-3], ["chrono-host-release", "resolve-install-v1", "--mise-tool",
                                         "chrono-tool", REPO, TAG])
            self.assertEqual(args[-2], "chrono-tool-macos-aarch64")
            self.assertIn(linux, ("chrono-tool-linux-x86_64", "chrono-tool-linux-aarch64"))
            result = pin.render(tool("1.2.1"), "chrono-tool")
            result = result.replace("chrono-tool-linux-x86_64", linux)
            return subprocess.CompletedProcess(args, 0, result, "")
        with patch.object(pin.subprocess, "run", side_effect=resolve) as run:
            target = pin.resolve_release(REPO, "chrono-tool", TAG, release, linux_arm64=True)
            self.assertEqual(target, tool("1.2.1", linux_arm64=True))
            self.assertEqual(run.call_count, 2)


if __name__ == "__main__":
    unittest.main()
