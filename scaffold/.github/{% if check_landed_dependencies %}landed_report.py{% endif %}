"""Read a landed check from the current host using the installed Rust reader."""
import os
import sys

if __name__ == "__main__":
    reader = os.environ.get("REPORT_READER", "chrono-ci")
    os.execvp(reader, [
        reader, "landed-report", *sys.argv[1:],
        "--runner", ".chrono-harness/bin/chrono-harness", "--upload-prefix", "host",
    ])
