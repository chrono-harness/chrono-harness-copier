import base64
import json
from pathlib import Path
import subprocess
import sys
import unittest
from unittest.mock import patch
from urllib.parse import parse_qs, urlparse

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / ".github/release"))
from adopt_component import adopt, branch_name


SOURCE = "chrono-harness/chrono-harness-pr"
TARGET = "chrono-harness/chrono-harness-example"
SOURCE_SHA = "1" * 40
BASE_SHA = "2" * 40
HEAD_SHA = "3" * 40
PIN = ".config/mise/conf.d/chrono-harness.toml"
TAG = "v0.1.23-alpha.192"
BRANCH = branch_name("chrono-pr", TAG)


class AdoptionTest(unittest.TestCase):
    def setUp(self):
        self.channels = ["preview"]
        self.branch = None
        self.pulls = []
        self.pending = []
        self.mutations = []
        self.failure = None
        self.tag_source = SOURCE_SHA

    def command(self, argv, *, input, capture_output, text, timeout):
        self.assertEqual(argv[:2], ["gh", "api"])
        self.assertEqual((capture_output, text, timeout), (True, True, 60))
        path = urlparse(argv[2]).path
        query = parse_qs(urlparse(argv[2]).query)
        payload = json.loads(input) if input is not None else None
        if payload is not None:
            self.assertEqual(argv[3:], ["--method", "POST", "--input", "-"])
            self.mutations.append((path, payload))

        if path == f"repos/{SOURCE}/contents/.chrono-harness/release.json":
            self.assertEqual(query, {"ref": [SOURCE_SHA]})
            response = self.file(json.dumps({"kind": "binary", "binary": "chrono-pr", "consumer": {
                "repository": TARGET, "branch": "dev", "pin": PIN, "update": self.channels,
            }}))
        elif path == f"repos/{SOURCE}/git/ref/tags/{TAG}":
            response = {"object": {"type": "commit", "sha": self.tag_source}}
        elif path == f"repos/{SOURCE}/releases/tags/{TAG}":
            response = {"tag_name": TAG}
        elif path == f"repos/{TARGET}/git/ref/heads/dev":
            response = {"object": {"sha": BASE_SHA}}
        elif path == f"repos/{TARGET}/contents/{PIN}":
            response = self.file("updated" if query == {"ref": [HEAD_SHA]} else "original")
        elif path == f"repos/{TARGET}/git/ref/heads/{BRANCH}":
            if self.branch is None:
                return subprocess.CompletedProcess(argv, 1, "", "gh: Not Found (HTTP 404)")
            response = {"object": {"sha": self.branch}}
        elif path == f"repos/{TARGET}/git/commits/{BASE_SHA}":
            response = {"tree": {"sha": "4" * 40}}
        elif path == f"repos/{TARGET}/git/commits/{HEAD_SHA}":
            response = {"parents": [{"sha": BASE_SHA}]}
        elif path == f"repos/{TARGET}/compare/{BASE_SHA}...{HEAD_SHA}":
            response = {"files": [{"filename": PIN}]}
        elif path == f"repos/{TARGET}/git/trees":
            response = {"sha": "5" * 40}
        elif path == f"repos/{TARGET}/git/commits":
            response = {"sha": HEAD_SHA}
        elif path == f"repos/{TARGET}/git/refs":
            self.branch = payload["sha"]
            if self.failure == "ref":
                raise subprocess.TimeoutExpired(argv, 60)
            response = {}
        elif path == f"repos/{TARGET}/pulls" and payload is not None:
            response = {"head": {"repo": {"full_name": TARGET}}, "state": "open", "html_url": "pull-url"}
            self.pulls = [response]
            if self.failure == "pull":
                raise subprocess.TimeoutExpired(argv, 60)
        elif path == f"repos/{TARGET}/pulls" and query.get("state") == ["all"]:
            self.assertEqual(query, {"state": ["all"], "base": ["dev"], "head": ["chrono-harness:" + BRANCH]})
            response = self.pulls
        elif path == f"repos/{TARGET}/pulls" and query.get("state") == ["open"]:
            self.assertEqual(argv[3:], ["--paginate", "--slurp"])
            response = [self.pending]
        else:
            self.fail(f"unexpected GitHub request {argv!r}")
        return subprocess.CompletedProcess(argv, 0, json.dumps(response), "")

    @staticmethod
    def file(document):
        return {"type": "file", "encoding": "base64", "content": base64.b64encode(document.encode()).decode()}

    def run_update(self, *, replay=False):
        with patch("adopt_component.subprocess.run", side_effect=self.command), patch(
            "adopt_component.update", return_value=("changed", "updated")
        ) as render:
            result = adopt(SOURCE, SOURCE_SHA, TAG, "preview", replay=replay)
        return result, render

    def test_open_atomically_writes_only_component_pin(self):
        result, render = self.run_update()
        self.assertEqual(result, {"state": "opened", "url": "pull-url"})
        render.assert_called_once_with("original", SOURCE, "chrono-pr", TAG, "preview", {"tag_name": TAG})
        tree, commit, ref, pull = [payload for _, payload in self.mutations]
        self.assertEqual(tree, {"base_tree": "4" * 40, "tree": [
            {"path": PIN, "type": "blob", "mode": "100644", "content": "updated"},
        ]})
        self.assertEqual(commit["parents"], [BASE_SHA])
        self.assertEqual(ref, {"ref": f"refs/heads/{BRANCH}", "sha": HEAD_SHA})
        self.assertEqual((pull["head"], pull["base"]), (BRANCH, "dev"))

    def test_closed_pr_preserves_a_rollback_and_stops_replay(self):
        self.pulls = [{"head": {"repo": {"full_name": TARGET}}, "state": "closed", "html_url": "old-pr"}]
        self.assertEqual(self.run_update()[0], {"state": "existing", "url": "old-pr", "pr_state": "closed"})
        self.assertEqual(self.mutations, [])

    def test_disabled_publication_and_explicit_recovery(self):
        self.channels = []
        result, render = self.run_update()
        self.assertEqual(result, {"state": "disabled"})
        render.assert_not_called()
        self.assertEqual(self.mutations, [])
        self.assertEqual(self.run_update(replay=True)[0]["state"], "opened")

    def test_event_older_than_pending_pr(self):
        newer = "v0.1.23-alpha.193"
        self.pending = [{"title": f"chore(deps): 更新 chrono-pr 至 {newer}", "head": {
            "ref": branch_name("chrono-pr", newer), "repo": {"full_name": TARGET},
        }}]
        self.assertEqual(self.run_update()[0], {"state": "superseded"})
        self.assertEqual(self.mutations, [])

    def test_mismatched_source_never_reaches_the_consumer(self):
        self.tag_source = "9" * 40
        with self.assertRaisesRegex(ValueError, "selected source commit"):
            self.run_update()
        self.assertEqual(self.mutations, [])

    def test_branch_and_pr_write_timeouts_read_back_the_original_result(self):
        self.failure = "ref"
        self.assertEqual(self.run_update()[0]["state"], "opened")
        self.assertEqual(len(self.mutations), 4)
        self.branch = HEAD_SHA
        self.pulls = []
        self.mutations = []
        self.failure = "pull"
        self.assertEqual(self.run_update()[0], {"state": "existing", "url": "pull-url", "pr_state": "open"})
        self.assertEqual(len(self.mutations), 1)


if __name__ == "__main__":
    unittest.main()
