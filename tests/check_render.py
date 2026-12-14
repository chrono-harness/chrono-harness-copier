"""Forward the original template check command to the local Rust build."""
import os
import subprocess
from pathlib import Path
import sys


def run(entrypoint):
    entry = Path(entrypoint)
    binary = subprocess.check_output(["sh", entry.parent / "checks.sh", "checks"], text=True).strip()
    os.execv(binary, [str(binary), entry.name, *sys.argv[1:]])


if __name__ == "__main__":
    run(__file__)
