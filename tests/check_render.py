"""Forward the original template check command to the bundled Rust executable."""
import os
from pathlib import Path
import sys


def run(entrypoint):
    entry = Path(entrypoint)
    kernel, _, _, _, machine = os.uname()
    platform = {"Darwin": "macos", "Linux": "linux"}[kernel]
    arch = {"arm64": "aarch64"}.get(machine, machine)
    binary = entry.parent / "checks" / "bin" / f"{platform}-{arch}"
    os.execv(binary, [str(binary), entry.name, *sys.argv[1:]])


if __name__ == "__main__":
    run(__file__)
