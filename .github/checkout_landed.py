"""Run the installed Rust dependency landing tool."""
import os
import sys

if __name__ == "__main__":
    selector = os.environ.get("LANDING_SELECTOR", "chrono-host-release")
    os.execvp(selector, [selector, "checkout-dependency-landing",
                         "--python-entry", __file__])
