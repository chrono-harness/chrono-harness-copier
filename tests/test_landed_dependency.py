import json
import os
import runpy
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

root = Path(__file__).resolve().parents[1]


class CompatibleUpdate(unittest.TestCase):
    def setUp(self):
        data = json.loads((root / "tests/fixtures/compatible-update.json").read_text())
        self.pull, self.commit, self.update = data["pull"], data["commit"], data["update"]
        self.samples = data["target_branch_samples"]
        self.admit = runpy.run_path(str(root / "verification/compatible_update.py"))["admit"]

    def test_only_an_admitted_head_produces_a_job_output(self):
        import io
        from subprocess import CalledProcessError
        from unittest.mock import mock_open
        env = {"GITHUB_EVENT_PATH": "event.json", "UPDATES": json.dumps([self.update]),
               "GITHUB_REPOSITORY": "org/repo", "GITHUB_OUTPUT": "job-output"}
        main = runpy.run_path(str(root / "verification/compatible_update.py"))["main"]
        with patch.dict(os.environ, env), patch.object(Path, "read_text",
                return_value=json.dumps({"pull_request": self.pull})), \
                patch("subprocess.check_output", return_value=json.dumps(self.commit)) as gh, \
                patch("builtins.open", mock_open()) as output, patch("sys.stdout", io.StringIO()):
            main()
            gh.assert_called_once_with(["gh", "api", "repos/org/repo/commits/" + "a"*40], timeout=30)
            output.assert_called_once_with("job-output", "a")
            output().write.assert_any_call("eligible=true")
            output.reset_mock()
            os.environ["UPDATES"] = "[]"
            main()
            gh.side_effect = CalledProcessError(1, "gh")
            with self.assertRaises(CalledProcessError):
                main()
            output.assert_not_called()

    def test_signed_cargo_minor_and_npm_patch(self):
        self.assertTrue(self.admit(self.pull, self.commit, [self.update]))
        self.pull["head"]["ref"] = "dependabot/npm_and_yarn/api/example-1.2.4"
        self.commit["files"][0]["filename"] = "api/package.json"
        self.commit["files"][1]["filename"] = "api/package-lock.json"
        self.commit["commit"]["message"] = self.commit["commit"]["message"].replace(
            "1.3.0", "1.2.4").replace("semver-minor", "semver-patch")
        self.update.update(packageEcosystem="npm_and_yarn", newVersion="1.2.4",
                           updateType="version-update:semver-patch")
        self.assertTrue(self.admit(self.pull, self.commit, [self.update]))

    def test_explicit_target_branch_is_not_a_manifest_subdirectory(self):
        for sample in self.samples:
            with self.subTest(head=sample["sha"]):
                pull = dict(self.pull, head={"sha": sample["sha"], "ref": sample["ref"]},
                            changed_files=len(sample["paths"]))
                files = [{"filename": path, "status": "modified"} for path in sample["paths"]]
                commit = dict(self.commit, sha=sample["sha"], files=files,
                              commit=dict(self.commit["commit"], message=sample["message"]))
                update = sample["update"]
                self.assertTrue(self.admit(pull, commit, [update]))
                for bad in (dict(update, targetBranch="main"), dict(update, directory="/other/dev"),
                            dict(update, directory="/dev"), dict(update, directory="/api/extra/dev")):
                    self.assertFalse(self.admit(pull, commit, [bad]))
                self.assertFalse(self.admit(dict(pull, base={"ref": "main"}), commit, [update]))
                files[0]["filename"] = update["directory"] + "/unexpected.json"
                self.assertFalse(self.admit(pull, commit, [update]))

    def test_mixed_directories_or_unrelated_ref_are_rejected(self):
        update = dict(self.update, directory="/api/dev")
        self.assertFalse(self.admit(self.pull, self.commit, [update]))
        self.pull["head"]["ref"] = "dependabot/cargo/api/dev/example-1.3.0"
        self.commit["files"][1]["filename"] = "api/dev/Cargo.lock"
        self.assertFalse(self.admit(self.pull, self.commit, [update]))

    def test_unknown_grouped_and_risky_updates_are_left_open(self):
        for updates in ([], [self.update, dict(self.update, newVersion="2.0.0")],
                        [{}], [dict(self.update, dependencyGroup="runtime")],
                        [dict(self.update, maintainerChanges=True)],
                        [dict(self.update, packageEcosystem="github_actions")],
                        [dict(self.update, updateType="version-update:semver-major")]):
            with self.subTest(updates=updates):
                self.assertFalse(self.admit(self.pull, self.commit, updates))

    def test_versions_require_stable_forward_compatible_changes(self):
        for old, new in (("0.20.0", "0.21.0"), ("0.10.0", "0.12.2"), ("1.0.0", "2.0.0"),
                         ("1.2.0", "1.3.0-beta"), ("1.2.3", "1.1.0"), ("1.2.3", "1.2.3"),
                         ("v1", "v2"), ("", "")):
            with self.subTest(old=old, new=new):
                message = self.commit["commit"]["message"].replace("1.2.3", old).replace("1.3.0", new)
                commit = dict(self.commit, commit=dict(self.commit["commit"], message=message))
                self.assertFalse(self.admit(self.pull, commit,
                                            [dict(self.update, prevVersion=old, newVersion=new)]))

    def test_rejects_stale_or_unsigned_evidence_and_non_manifest_changes(self):
        for bad in (dict(self.commit, sha="b"*40), dict(self.commit, author=None),
                    dict(self.commit, commit={"verification": {"verified": False}}),
                    dict(self.commit, files=self.commit["files"][:1])):
            self.assertFalse(self.admit(self.pull, bad, [self.update]))
        self.assertFalse(self.admit(dict(self.pull, commits=2), self.commit, [self.update]))
        self.commit["files"][1]["filename"] = ".github/workflows/check.yml"
        self.assertFalse(self.admit(self.pull, self.commit, [self.update]))


class LandedReports(unittest.TestCase):
    def test_original_command_forwards_to_the_selected_reader(self):
        script, = (root / "scaffold/.github").glob("*landed_report.py*")
        for env, reader in (({}, "chrono-ci"), ({"REPORT_READER": "/fixed path/chrono-ci"}, "/fixed path/chrono-ci")):
            with self.subTest(reader=reader), patch.dict(os.environ, env, clear=True), \
                    patch.object(sys, "argv", [str(script), "base", "candidate"]), \
                    patch("os.execvp") as execute:
                runpy.run_path(str(script), run_name="__main__")
                from pathlib import Path
                code = sys._getframe().f_code
                ranges = hasattr(code, "co_positions") and next(code.co_positions())[2] is not None
                color = False
                if sys.version_info >= (3, 13):
                    from _colorize import can_colorize
                    color = can_colorize(file=sys.stderr)
                execute.assert_called_once_with(reader, [
                    reader, "landed-report-python-trace", "{{ landed_report_origin }}", str(script),
                    Path.read_bytes.__code__.co_filename, sys.version,
                    f"{int(ranges)}/{getattr(sys, 'get_int_max_str_digits', lambda: 0)()}/{sys.getrecursionlimit()}",
                    os.environ.__getitem__.__code__.co_filename, "color" if color else "plain",
                    "base", "candidate",
                ])


if __name__ == "__main__":
    unittest.main()
