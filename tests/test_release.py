"""Expose the bundled Rust release checks through the existing unittest command."""
import os
from pathlib import Path
import subprocess
import unittest

kernel, _, _, _, machine = os.uname()
platform = {"Darwin": "macos", "Linux": "linux"}[kernel]
architecture = {"arm64": "aarch64"}.get(machine, machine)
binary = Path(__file__).resolve().parent / "checks" / "bin" / f"{platform}-{architecture}"


def install_cases():
    def run_case(case):
        identifier = f"{type(case).__name__}.{case._testMethodName}"
        result = subprocess.run([binary, "release-case", identifier], capture_output=True, text=True)
        if result.returncode:
            case.fail(result.stderr or f"{identifier} exited {result.returncode}")

    for identifier in subprocess.check_output([binary, "release-cases"], text=True).splitlines():
        name, method = identifier.split(".")
        if name not in globals():
            globals()[name] = type(name, (unittest.TestCase,), {"__module__": __name__})
        setattr(globals()[name], method, run_case)


install_cases()
if __name__ == "__main__":
    unittest.main()
