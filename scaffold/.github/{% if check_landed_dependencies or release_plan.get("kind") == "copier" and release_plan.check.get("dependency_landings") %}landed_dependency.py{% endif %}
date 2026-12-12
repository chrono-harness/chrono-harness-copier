"""Pass the original workflow arguments to the installed Rust selector."""
import os
import sys

if __name__ == "__main__":
    selector = os.environ.get("LANDING_SELECTOR", "chrono-host-release")
    code = sys._getframe().f_code
    style = "plain"
    if (3, 11) <= sys.version_info < (3, 14) and next(code.co_positions())[2] is not None:
        style = "ranges"
    if sys.version_info >= (3, 13):
        from _colorize import can_colorize
        if can_colorize(file=sys.stderr):
            style = "color"
    os.execvp(selector, [
        selector, "select-dependency-landing", "--workflow-python-trace",
        __file__, style, *sys.argv[1:],
    ])
