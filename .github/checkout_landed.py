"""Check out an identified merge from the protected dev history for the Copier checks."""
import os
import re
import subprocess


def checkout(candidate, base):
    if not all(re.fullmatch(r"[0-9a-f]{40}", sha) for sha in (candidate, base)):
        raise ValueError("expected full commit IDs for the landed merge and first parent")
    tip = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
    subprocess.run(["git", "merge-base", "--is-ancestor", candidate, tip], check=True)
    parent = subprocess.check_output(["git", "rev-parse", candidate + "^1"], text=True).strip()
    if parent != base:
        raise ValueError("landed merge first parent differs from the selected base")
    subprocess.run(["git", "checkout", "--detach", candidate], check=True)
    if subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip() != candidate:
        raise ValueError("checkout did not reach the selected merge")


if __name__ == "__main__":
    checkout(os.environ["CANDIDATE"], os.environ["BASE"])
