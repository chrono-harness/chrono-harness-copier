"""Run the installed Rust dependency landing tool."""
import os
import sys

if __name__ == "__main__":
    selector = os.environ.get("LANDING_SELECTOR", "chrono-host-release")
    os.execvp(selector, [selector, "recover-dependency-landing",
                         "--python-entry", str(sys.version_info.minor), *sys.argv[1:]])
