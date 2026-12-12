import contextlib
import io
import os
from pathlib import Path
import runpy
import sys
import unittest
from unittest.mock import patch


LAUNCHER = str(Path(__file__).resolve().parents[1] / '.github/release/publish_pin.py')


class PublishTests(unittest.TestCase):
    def test_passes_parsed_values_and_template_location_to_publisher(self):
        for options, expected in [
            ([], []),
            (['--b=--binary-value', '--c', 'tool with spaces', '--refresh-a'],
             ['--binary=--binary-value', '--companion=tool with spaces', '--refresh-action']),
        ]:
            with self.subTest(options=options):
                argv = [LAUNCHER, '--repo=old', '--repo=owner/repo', '--source-sha=abc', '--tag=v1', *options]
                with patch.object(sys, 'argv', argv), patch.dict(os.environ, COLUMNS='51'), patch('os.execvp') as execute:
                    runpy.run_path(LAUNCHER, run_name='__main__')
                execute.assert_called_once_with('chrono-host-release', [
                    'chrono-host-release', 'publish-component-action', '--copier-cli', LAUNCHER,
                    '51', '--repository=owner/repo', '--source-sha=abc', '--tag=v1', *expected,
                ])

    def test_help_and_argument_errors_use_the_current_interpreter_before_execution(self):
        for option, code, fragment in [('--help', 0, '--refresh-action'), ('--r', 2, 'ambiguous option')]:
            stdout, stderr = io.StringIO(), io.StringIO()
            with self.subTest(option=option), patch.object(sys, 'argv', [LAUNCHER, option]), patch('os.execvp') as execute:
                with contextlib.redirect_stdout(stdout), contextlib.redirect_stderr(stderr), self.assertRaises(SystemExit) as result:
                    runpy.run_path(LAUNCHER, run_name='__main__')
                self.assertEqual(result.exception.code, code)
                self.assertIn(fragment, (stderr if code else stdout).getvalue())
                self.assertEqual((stdout if code else stderr).getvalue(), '')
                execute.assert_not_called()


if __name__ == '__main__':
    unittest.main()
