"""A host with its own source coordinates and an adjacent native extension."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import release_diagnostics

raise SystemExit(release_diagnostics.run(sys.argv[1], __file__, sys.argv[2]))
