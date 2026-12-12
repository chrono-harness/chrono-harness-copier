"""Publish a fixed mise recipe in the component's own repository."""
import argparse
import os
import shutil


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repository", required=True)
    parser.add_argument("--source-sha", required=True)
    parser.add_argument("--tag", required=True)
    parser.add_argument(
        "--binary", help="command registered by a publisher that does not use a Copier release plan"
    )
    parser.add_argument("--companion", help="second command published as part of the same release")
    parser.add_argument("--refresh-action", action="store_true", help="refresh the current version's installation Action")
    args = parser.parse_args()
    publisher = [
        "chrono-host-release", "publish-component-action", "--copier-cli",
        __file__, str(shutil.get_terminal_size().columns),
        f"--repository={args.repository}", f"--source-sha={args.source_sha}", f"--tag={args.tag}",
    ]
    if args.binary is not None:
        publisher.append(f"--binary={args.binary}")
    if args.companion is not None:
        publisher.append(f"--companion={args.companion}")
    if args.refresh_action:
        publisher.append("--refresh-action")
    os.execvp(publisher[0], publisher)
