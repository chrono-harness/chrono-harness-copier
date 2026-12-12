import json
import os
import runpy
from pathlib import Path
import sys
import unittest
from unittest.mock import Mock, patch

root = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(root / ".github"))
from urllib.error import HTTPError
from landed_dependency import bind, pr_check_landing
from recover_landing import recover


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


class GitHubRead(unittest.TestCase):
    def test_token_uses_authenticated_gh_and_surfaces_its_error(self):
        import landed_dependency
        from subprocess import CalledProcessError

        with patch.dict(os.environ, {"GH_TOKEN": "fixture"}), \
                patch.object(landed_dependency.subprocess, "check_output", return_value=b'{"id":1}') as gh, \
                patch.object(landed_dependency, "urlopen") as anonymous:
            self.assertEqual(landed_dependency.public_read("org/repo", "pulls/1"), {"id": 1})
            gh.assert_called_once_with(["gh", "api", "repos/org/repo/pulls/1"], timeout=30)
            gh.side_effect = CalledProcessError(1, "gh")
            with self.assertRaises(CalledProcessError):
                landed_dependency.public_read("org/repo", "pulls/1")
            anonymous.assert_not_called()


class LandedDependency(unittest.TestCase):
    def setUp(self):
        data = json.loads((root / "tests/fixtures/landed-dependency.json").read_text())
        self.run, self.pull, self.commit = data["run"], data["pull"], data["commit"]
        self.repo, self.sha = self.run["repository"]["full_name"], self.run["head_sha"]
        self.routes = {
            "actions/runs/45895050659/attempts/1": self.run,
            f"commits/{self.sha}/pulls?per_page=100&page=1": data["associated"],
            "pulls/108": self.pull,
            f"git/commits/{self.sha}": self.commit,
        }
        self.read = Mock(side_effect=self.routes.__getitem__)

    def native(self):
        return bind(self.repo, "workflow_run", {"workflow_run": self.run}, self.read)

    def recover_by_number(self, existing, sources=None):
        run = dict(self.run, created_at="2026-11-27T00:00:00Z")
        prefix = f"repos/{self.repo}/"
        def response(*args):
            if args[:3] == ("api", "--paginate", "--slurp"):
                path = args[3][len(prefix):]
                if path == f"actions/runs?event=dynamic&head_sha={self.sha}&per_page=100":
                    rows = [run] if sources is None else sources
                else:
                    self.assertEqual(path, "actions/workflows/copier.yml/runs?branch=dev&created=%3E%3D2026-11-27T00%3A00%3A00Z&per_page=100")
                    rows = existing
                return json.dumps([{"total_count": len(rows), "workflow_runs": []},
                                   {"total_count": len(rows), "workflow_runs": rows}])
            if args[0] == "workflow":
                self.assertEqual(args, ("workflow", "run", "copier.yml", "--repo", self.repo,
                                        "--ref", "dev", "-f", "codeql_attempt=45895050659/1"))
                return "recovery run URL"
            command, route = args
            self.assertEqual(command, "api")
            self.assertTrue(route.startswith(prefix))
            return json.dumps(self.routes[route[len(prefix):]])
        with patch("recover_landing.gh", side_effect=response) as cli:
            result = recover(self.repo, 108, "copier.yml")
        return result, [call for call in cli.call_args_list if call.args[0] == "workflow"]

    def test_pr_recovery_dispatches_the_original_attempt_once(self):
        result, dispatches = self.recover_by_number([])
        self.assertEqual(len(dispatches), 1)
        self.assertEqual(result["outcome"], "dispatched")
        self.assertEqual(result["landing"]["sha"], self.sha)
        self.assertEqual(result["receipt"], "recovery run URL")

    def test_pr_recovery_reuses_prior_dispatch_after_dev_moves(self):
        earlier = dict(display_title="CodeQL 45895050659/1", event="workflow_dispatch",
                       html_url="previous run URL", run_attempt=1,
                       head_sha="a"*40, status="completed", conclusion="failure")
        result, dispatches = self.recover_by_number([earlier])
        self.assertEqual(dispatches, [])
        self.assertEqual(result["outcome"], "existing")
        self.assertEqual(result["runs"][0]["conclusion"], "failure")

    def test_pr_recovery_rejects_missing_or_ambiguous_sources(self):
        for rows in ([], [self.run, self.run]):
            with self.assertRaisesRegex(ValueError, "expected one successful CodeQL"):
                self.recover_by_number([], rows)

    def recovery(self, source="45895050659/1"):
        return bind(self.repo, "workflow_dispatch", {"inputs": {"codeql_attempt": source}}, self.read)

    def make_pr_check(self):
        pr = dict(self.pull, head=dict(self.pull["head"], ref="dependabot/cargo/dev/real"),
                  auto_merge=dict(self.pull["auto_merge"], merge_method="merge"))
        run = dict(self.run, event="pull_request", path=".github/workflows/check.yml",
                   head_sha=pr["head"]["sha"], head_branch=pr["head"]["ref"], actor=pr["user"])
        self.routes[f"commits/{run['head_sha']}/pulls?per_page=100&page=1"] = [pr]
        self.routes["pulls/108"] = pr
        return run, pr

    def test_pr_check_replays_both_parents_without_a_write_after_merge(self):
        run, pr = self.make_pr_check()
        merge = Mock()
        result = pr_check_landing(self.repo, run["path"], run, self.read, merge)
        self.assertEqual((result["pr"], result["sha"], result["head"], result["base"]),
                         (108, self.sha, pr["head"]["sha"], self.commit["parents"][0]["sha"]))
        self.assertEqual(result["pr_check_run"], run["id"])
        merge.assert_not_called()
        self.assertEqual(result, pr_check_landing(self.repo, run["path"], run, self.read))

    def test_pending_auto_merge_finishes_or_reconciles_both_writers(self):
        for racing in (False, True):
            with self.subTest(racing=racing):
                run, pr = self.make_pr_check()
                self.routes["pulls/108"] = dict(pr, state="open", merged=False)
                def finish(repo, number, head):
                    self.assertEqual((repo, number, head), (self.repo, 108, pr["head"]["sha"]))
                    self.routes["pulls/108"] = pr
                    if racing:
                        raise HTTPError("merge", 405, "already merged", {}, None)
                    return {"merged": True, "sha": self.sha}
                result = pr_check_landing(self.repo, run["path"], run, self.read, finish)
                self.assertEqual(result["sha"], self.sha)

    def test_pr_check_leaves_failed_protection_and_readonly_pending_visible(self):
        run, pr = self.make_pr_check()
        self.routes["pulls/108"] = dict(pr, state="open", merged=False)
        with self.assertRaisesRegex(ValueError, "has not merged"):
            pr_check_landing(self.repo, run["path"], run, self.read)
        rejected = Mock(side_effect=HTTPError("merge", 405, "required checks", {}, None))
        with self.assertRaisesRegex(ValueError, "protected merge did not land"):
            pr_check_landing(self.repo, run["path"], run, self.read, rejected)
        rejected.assert_called_once_with(self.repo, 108, pr["head"]["sha"])

    def test_pr_check_rejects_untrusted_or_stale_input_before_any_write(self):
        for field, value in (("head_repository", {"full_name":"other/fork"}), ("actor", {"login":"other"}),
                             ("path", ".github/workflows/other.yml"), ("event", "push"),
                             ("conclusion", "failure"), ("head_branch", "feature/other")):
            run, _ = self.make_pr_check()
            merge = Mock()
            with self.assertRaisesRegex(ValueError, "expected the successful"):
                pr_check_landing(self.repo, ".github/workflows/check.yml", dict(run, **{field:value}), self.read, merge)
            merge.assert_not_called()
        for change in ({"auto_merge":None}, {"draft":True},
                       {"head":dict(self.pull["head"], ref="another-branch")},
                       {"base":dict(self.pull["base"], ref="main")}):
            run, pr = self.make_pr_check()
            self.routes["pulls/108"] = dict(pr, merged=False, state="open", **change)
            merge = Mock()
            with self.assertRaises(ValueError):
                pr_check_landing(self.repo, run["path"], run, self.read, merge)
            merge.assert_not_called()

    def test_original_notification_and_recovery_bind_the_same_landed_commit(self):
        result = self.native()
        self.assertEqual(result, self.recovery())
        self.assertEqual(result, {
            "pr": 108, "base": self.commit["parents"][0]["sha"],
            "head": self.pull["head"]["sha"], "sha": self.sha,
            "codeql_run": 45895050659, "codeql_attempt": 1,
        })

    def test_failed_or_other_upstream_never_selects_source(self):
        for field, value in (("event", "pull_request"), ("path", ".github/workflows/codeql.yml"),
                             ("head_branch", "main"), ("conclusion", "failure"),
                             ("head_repository", {"full_name": "elsewhere/fork"})):
            old = self.run[field]
            self.run[field] = value
            with self.assertRaises(ValueError):
                self.native()
            self.run[field] = old
        self.read.assert_not_called()

    def test_mismatched_attempt_and_malformed_recovery(self):
        self.run["run_attempt"] = 2
        with self.assertRaises(ValueError):
            self.recovery()
        with self.assertRaises(ValueError):
            self.recovery("45895050659/0")

    def test_human_merge_is_skipped_and_cannot_be_recovered_as_a_bot_merge(self):
        self.pull["merged_by"]["login"] = "owner"
        self.assertIsNone(self.native())
        with self.assertRaises(ValueError):
            self.recovery()

    def test_wrong_or_ambiguous_merge_cannot_select_code(self):
        self.commit["parents"].reverse()
        with self.assertRaises(ValueError):
            self.native()
        key = f"commits/{self.sha}/pulls?per_page=100&page=1"
        self.routes[key] *= 2
        with self.assertRaises(ValueError):
            self.native()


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


class ProtectedCheckout(unittest.TestCase):
    def test_only_the_registered_parent_and_protected_ancestor_can_be_checked_out(self):
        import checkout_landed
        from unittest.mock import call, patch
        from subprocess import CalledProcessError

        candidate, base, tip = "a" * 40, "b" * 40, "c" * 40
        with patch.object(checkout_landed.subprocess, "check_output") as read, \
                patch.object(checkout_landed.subprocess, "run") as run:
            with self.assertRaisesRegex(ValueError, "full commit IDs"):
                checkout_landed.checkout("dev", base)
            read.assert_not_called()
            run.side_effect = CalledProcessError(1, "git merge-base")
            read.return_value = tip
            with self.assertRaises(CalledProcessError):
                checkout_landed.checkout(candidate, base)
            run.assert_called_once_with(["git", "merge-base", "--is-ancestor", candidate, tip], check=True)
            run.reset_mock()
            run.side_effect = None
            read.side_effect = [tip, tip]
            with self.assertRaisesRegex(ValueError, "first parent"):
                checkout_landed.checkout(candidate, base)
            self.assertEqual(run.call_count, 1)
            run.reset_mock()
            read.side_effect = [tip, base, candidate]
            checkout_landed.checkout(candidate, base)
            self.assertEqual(run.call_args_list, [
                call(["git", "merge-base", "--is-ancestor", candidate, tip], check=True),
                call(["git", "checkout", "--detach", candidate], check=True)])
            read.side_effect = [tip, base, tip]
            with self.assertRaisesRegex(ValueError, "selected merge"):
                checkout_landed.checkout(candidate, base)


if __name__ == "__main__":
    unittest.main()
