import os
from pathlib import Path
import runpy
import subprocess
import sys
import unittest
from unittest.mock import patch

root = Path(__file__).resolve().parents[1]


class CompatibleUpdate(unittest.TestCase):
    def _run(self):
        kernel, _, _, _, machine = os.uname()
        platform = {"Darwin": "macos", "Linux": "linux"}[kernel]
        arch = {"arm64": "aarch64"}.get(machine, machine)
        binary = root / "tests" / "checks" / "bin" / f"{platform}-{arch}"
        subprocess.run([binary, "compatible-case", self._testMethodName], check=True)

    def test_only_an_admitted_head_produces_a_job_output(self):
        self._run()

    def test_signed_cargo_minor_and_npm_patch(self):
        self._run()

    def test_explicit_target_branch_is_not_a_manifest_subdirectory(self):
        self._run()

    def test_mixed_directories_or_unrelated_ref_are_rejected(self):
        self._run()

    def test_unknown_grouped_and_risky_updates_are_left_open(self):
        self._run()

    def test_versions_require_stable_forward_compatible_changes(self):
        self._run()

    def test_rejects_stale_or_unsigned_evidence_and_non_manifest_changes(self):
        self._run()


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
