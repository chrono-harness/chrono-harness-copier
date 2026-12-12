"""Forward the workflow and original command to the same Rust classifier."""
import os


if __name__ == "__main__":
    tool = os.environ.get("UPDATE_CLASSIFIER", "chrono-host-release")
    os.execvp(tool, [tool, "classify-compatible-update"])
