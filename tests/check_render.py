"""Forward the original template check command to the bundled Rust executable."""
import os
from pathlib import Path
import sys

entry = Path(__file__)
kernel, _, _, _, machine = os.uname()
platform = {"Darwin": "macos", "Linux": "linux"}[kernel]
arch = {"arm64": "aarch64"}.get(machine, machine)
binary = entry.parent / "checks" / "bin" / f"{platform}-{arch}"
os.execv(binary, [str(binary), entry.name, *sys.argv[1:]])
