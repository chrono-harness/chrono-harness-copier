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


def tool(version):
    binary = "chrono-tool"
    platforms = {k: {"url": f"https://github.com/{REPO}/releases/download/v{version}/{binary}-{suffix}",
                     "checksum": "sha256:" + "d" * 64} for k, suffix in pin.PLATFORMS.items()}
    return {"version": version, "bin": binary, "platforms": platforms}


class PublishTests(unittest.TestCase):
    old = None

    def fake(self, argv, **kw):
        path = next(x for x in argv if x.startswith("repos/")).removeprefix("repos/" + REPO + "/")
        data = json.loads(kw["input"]) if kw.get("input") else None
        if path == "git/ref/tags/" + TAG:
            obj = {"object": {"sha": SRC, "type": "commit"}}
        elif path.startswith("contents/.chrono-harness/release.json?ref=" + SRC):
            obj = {"content": base64.b64encode(b'{"binary":"chrono-tool"}').decode()}
        elif path == "releases/tags/" + TAG:
            obj = {"draft": False, "tag_name": TAG}
        elif path.startswith("git/ref/heads/"):
            if self.old is None:
                return subprocess.CompletedProcess(argv, 1, "", "Not Found (HTTP 404)")
            obj = {"object": {"sha": REF}}
        elif path.startswith("contents/mise.toml?ref=" + REF):
            obj = {"content": base64.b64encode(self.old.encode()).decode()}
        elif path == "git/trees":
            self.assertEqual(data["tree"][0]["content"], pin.render(tool("1.2.1"), "chrono-tool"))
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

    def run_publish(self):
        self.writes = []
        with patch.object(pin.subprocess, "run", side_effect=self.fake), patch.object(
            pin, "resolve_release", return_value=tool("1.2.1")
        ):
            return pin.publish(REPO, SRC, TAG)

    def test_initial_and_fast_forward(self):
        self.assertEqual(self.run_publish(), NEW)
        self.assertEqual(self.writes, ["git/refs"])
        self.old = pin.render(tool("1.2.0"), "chrono-tool")
        self.assertEqual(self.run_publish(), NEW)
        self.assertEqual(self.writes, ["git/refs/heads/component-actions/stable"])

    def test_replay_and_late_release(self):
        for version in ("1.2.1", "1.2.2"):
            self.old = pin.render(tool(version), "chrono-tool")
            self.assertEqual(self.run_publish(), REF)
            self.assertEqual(self.writes, [])

    def test_refuse_changed_digest_on_existing_version(self):
        self.old = pin.render(tool("1.2.1"), "chrono-tool").replace("d" * 64, "e" * 64)
        with self.assertRaisesRegex(ValueError, "digests changed"):
            self.run_publish()


if __name__ == "__main__":
    unittest.main()
