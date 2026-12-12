"""Run the installed release publish command with this interpreter's diagnostics."""
import platform
import sys
from pathlib import Path


if __name__ == "__main__":
    sys.path.insert(0, str(Path(__file__).parent / "python" / (sys.platform + "-" + platform.machine())))
    import release_diagnostics
    raise SystemExit(release_diagnostics.run("publish-template-release", __file__, Path(__file__).with_name("diagnostic-sources.json")))
