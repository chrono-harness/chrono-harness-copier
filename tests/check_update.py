"""Check a host edit against successive rendered guides, with an in-memory Git merge fixture."""
import json
from pathlib import Path
import sys
from unittest import TestCase

from merge3 import Merge3


def merge_guide(previous, host, incoming):
    merge = Merge3(previous.splitlines(True), host.splitlines(True), incoming.splitlines(True))
    merged = []
    for kind, *regions in merge.merge_groups():
        if kind == "conflict":
            raise ValueError("conflicting host and template edits to CLAUDE.md")
        merged.extend(regions[0])
    return "".join(merged)


def check_updates(stage):
    check = TestCase()
    previous = (stage / "default" / "CLAUDE.md").read_text()
    note = "保留这条宿主指令。\n"
    host = previous + note

    for selection in ("test-git", "empty", "instructions"):
        rendered = stage / selection
        check.assertEqual((rendered / "AGENTS.md").readlink(), Path("CLAUDE.md"))
        incoming = (rendered / "AGENTS.md").read_text()
        host = merge_guide(previous, host, incoming)
        check.assertEqual(host, incoming + note, selection)
        previous = incoming

        check.assertEqual("## job.wait" in host, selection == "instructions")
        check.assertEqual((rendered / "docs/licenses/trureturing-Apache-2.0.txt").exists(),
                          selection == "instructions")
        if selection == "test-git":
            config = (rendered / ".config/mise/conf.d/chrono-harness.toml").read_text()
            check.assertIn("http:chrono-test-git-profile", config)
            request = json.loads((rendered / ".chrono-harness/installer/request.json").read_bytes())
            check.assertIn({"command": "chrono-test-git-profile",
                            "repository": "chrono-harness/chrono-harness-test-git",
                            "selector": "pinned"}, request["tools"])
            check.assertFalse((rendered / ".chrono-harness/pr.json").exists())
        elif selection == "empty":
            check.assertFalse((rendered / ".chrono-harness/install-tools.sh").exists())
            check.assertFalse((rendered / ".config/mise/conf.d/selected-chrono-harness.toml").exists())

    # A local edit inside a rule that disappears on deselection overlaps the template change.
    locally_edited = host.replace("## job.wait", "## 本地等待约定", 1)
    with check.assertRaisesRegex(ValueError, "conflicting host and template edits"):
        merge_guide(previous, locally_edited, (stage / "empty" / "CLAUDE.md").read_text())


if __name__ == "__main__":
    check_updates(Path(sys.argv[1]))
