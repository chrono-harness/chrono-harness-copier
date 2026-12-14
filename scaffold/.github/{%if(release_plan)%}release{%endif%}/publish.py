"""Run the installed release publish command with this interpreter's diagnostics."""
import platform
import subprocess
import sys
import tempfile
from pathlib import Path


if __name__ == "__main__":
    entry = Path(__file__).absolute()
    with tempfile.TemporaryDirectory() as temp:
        subprocess.run(["sh", entry.with_name("diagnostics.sh"), entry.parents[2],
                        sys.platform + "-" + platform.machine(), temp], check=True)
        sys.path.insert(0, temp)
        import release_diagnostics
    raise SystemExit(release_diagnostics.run("publish-template-release", __file__))
