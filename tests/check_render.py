"""Verify the default installation and explicit tool choices."""
import json
import os
import subprocess
import tempfile
from pathlib import Path
import sys
import tomllib
from unittest import TestCase

check = TestCase()

empty, selected, full, diagnostics, bootstrap, release, inputs, routes, cost, worktree, filemap, mixed, projects, judge_ci, workflow, test_git = map(Path, sys.argv[1:])
manifest = Path(".config/mise/conf.d/chrono-harness.toml")
installer_dir = Path(".chrono-harness/installer")
self_request = json.loads((installer_dir / "request.json").read_text())
self_pins = tomllib.loads(manifest.read_text())["tools"]
seed = (installer_dir / "mise.toml").read_bytes()
check.assertEqual(self_request["selection"], "mise-overlay")
check.assertIs(self_request["bind_registered"], True)
check.assertEqual([r["command"] for r in self_request["tools"]],
                  sorted(key[5:] for key in self_pins if key.startswith("http:chrono-")))
for host in (full, selected, diagnostics, bootstrap, release, inputs, routes, cost, worktree,
             filemap, mixed, projects, judge_ci, workflow, test_git, full.parent / "install-channels"):
    pins = tomllib.loads((host / manifest).read_text())["tools"]
    request = json.loads((host / installer_dir / "request.json").read_text())
    check.assertEqual((host / installer_dir / "mise.toml").read_bytes(), seed)
    check.assertEqual(request["selection"], "receipt")
    check.assertEqual(request["bind_registered"], (host / ".chrono-harness/config.json").is_file())
    check.assertEqual(request["resolver"], self_request["resolver"])
    check.assertEqual([r["command"] for r in request["tools"]],
                      sorted(key[5:] for key in pins if key.startswith("http:chrono-")))
    for tool in request["tools"]:
        name = tool["command"]
        url = pins[f"http:{name}"]["platforms"]["linux-x64"]["url"]
        check.assertEqual(tool["repository"], url.split("github.com/")[1].split("/releases/")[0])
        expected = {"chrono-test-git": "v1.2.3", "chrono-test-git-profile": "preview"} if host.name == "install-channels" else {}
        check.assertEqual(tool["selector"], expected.get(name, "pinned"))
    check.assertEqual((host / ".chrono-harness/install-tools.sh").read_bytes(),
                      Path(".chrono-harness/install-tools.sh").read_bytes())
check.assertFalse((empty / installer_dir).exists())
no_tools = full.parent / "empty-custom-check"
check.assertFalse((no_tools / installer_dir).exists())
check.assertEqual((no_tools / ".chrono-harness/install-tools.sh").read_text(), "#!/bin/sh\nexec mise install\n")
chinese = full.parent / "chinese"
for host, branches, runner, name in (
    (full, ["dev", "main"], "ubuntu-24.04", "check"),
    (full.parent / "strict", ["main"], "macos-15", "Host check"),
):
    ci = json.loads((host / ".chrono-harness/ci/github.json").read_text())
    collection = ci["collection"]
    check.assertEqual((collection["push_branches"], collection["pull_request_branches"]), (branches, branches))
    check.assertEqual(collection["name"], name)
    check.assertEqual({collection["runs_on"], ci["units"]["setup"]["runs_on"], ci["job_gating"]["detector"]["runs_on"]}, {runner})
    check.assertTrue((host / ci["standalone_profile"]).is_file())
check.assertIn("language: en", (full / ".chrono-harness/template-answers.yml").read_text())
check.assertIn("language: zh-CN", (chinese / ".chrono-harness/template-answers.yml").read_text())
check.assertEqual(tomllib.loads((full / manifest).read_text())["env"]["CHRONO_INSTRUCTIONS_LOCALE"], "en")
check.assertEqual(tomllib.loads((chinese / manifest).read_text())["env"]["CHRONO_INSTRUCTIONS_LOCALE"], "zh-CN")
check.assertIn("Refresh the root guide", (full / ".chrono-harness/USAGE.md").read_text())
check.assertIn("刷新根指南", (chinese / ".chrono-harness/USAGE.md").read_text())
check.assertIn("CHRONO_ROADMAP_LANGUAGE: en", (full / ".github/workflows/issue-roadmap.yml").read_text())
roadmap = Path(".github/workflows/issue-roadmap.yml")
check.assertFalse((empty / roadmap).exists())
check.assertEqual((chinese / roadmap).read_bytes(), roadmap.read_bytes())

for path in [Path(".github/PULL_REQUEST_TEMPLATE.md"), *Path(".github/ISSUE_TEMPLATE").glob("*.yml")]:
    check.assertEqual((full / path).read_bytes(), (Path("locales/en") / path).read_bytes())
    check.assertEqual((chinese / path).read_bytes(), path.read_bytes())
    check.assertFalse((empty / path).exists(), empty / path)

dependabot = Path(".github/dependabot.yml")
auto_merge = Path(".github/workflows/dependabot-auto-merge.yml")
check.assertTrue(not (empty / dependabot).exists() and not (empty / auto_merge).exists())
check.assertTrue((full / auto_merge).is_file())
settings = (full / dependabot).read_text()
for fragment in ("package-ecosystem: github-actions", "interval: daily", "chrono-harness/*"):
    check.assertIn(fragment, settings)
check.assertNotIn("release_verifier_workflow:", (full / ".chrono-harness/template-answers.yml").read_text())
manual = full.parent / "expiring-checks"
check.assertEqual((manual / dependabot).read_bytes(), (selected / dependabot).read_bytes())
check.assertFalse((manual / auto_merge).exists())
landing = Path(".github/workflows/check-landed-dependency.yml")
check.assertTrue((selected / landing).is_file() and not (full / landing).exists())
check.assertTrue((selected / ".github/landed_report.py").is_file() and not (full / ".github/landed_report.py").exists())
check.assertEqual((selected / ".github/landed_dependency.py").read_bytes(), Path(".github/landed_dependency.py").read_bytes())
check.assertFalse((manual / landing).exists())
settings = (selected / dependabot).read_text()
for fragment in ["package-ecosystem: cargo", "/crates/a", "/crates/b", "groups:", "interval: daily",
                 "package-ecosystem: github-actions", "target-branch: release", "target-branch: dev"]:
    check.assertIn(fragment, settings, (fragment, settings))
check.assertIn('branches: ["dev"]', (selected / auto_merge).read_text())
default_branch = full.parent / "local-check-retention"
check.assertNotIn("target-branch: dev", (default_branch / dependabot).read_text())
check.assertIn("target-branch: release", (default_branch / dependabot).read_text())
merge_workflow = (default_branch / auto_merge).read_text()
check.assertIn("github.event.pull_request.base.ref == github.event.repository.default_branch", merge_workflow)
check.assertNotIn("branches:", merge_workflow)
for fragment in ["pull_request:", "github.event.pull_request.user.login == 'dependabot[bot]'",
                 "github.event.pull_request.head.repo.full_name == github.repository",
                 "!github.event.pull_request.head.repo.fork", "!github.event.pull_request.draft",
                 "contents: write", "pull-requests: write",
                 "github.event.pull_request.head.sha", 'gh pr merge --auto --merge --match-head-commit "$HEAD_SHA" "$PR_URL"']:
    check.assertIn(fragment, merge_workflow, fragment)
check.assertTrue("uses:" not in merge_workflow and merge_workflow.count("run:") == 1)

retention_host = full.parent / "local-check-retention"
policy = Path(".chrono-harness/retention.json")
default_policy = Path(".chrono-harness/default-retention.json")
request = Path(".chrono-harness/maintain-checks.json")
for host in (empty, full, selected):
    for optional_file in (policy, default_policy, request, Path(".chrono-harness/retention-setup/mise.toml")):
        check.assertFalse((host / optional_file).exists())
retention_config = tomllib.loads((retention_host / manifest).read_text())
check.assertEqual(set(retention_config["tools"]), {"http:chrono-harness"})
check.assertEqual(retention_config["tasks"]["harness-maintain-checks"]["run"], f"chrono-harness retention --host-root . --request {request}")
check.assertEqual(json.loads((retention_host / request).read_bytes()), {"operation": "maintain"})
check.assertEqual(json.loads((full.parent / "expiring-checks" / request).read_bytes()), {
    "operation": "maintain",
    "expire_local_check_slots": [".chrono-harness/state/collection/check.json", ".chrono-harness/state/other/a b.json"],
})
# The combined timer preserves report stdout and attempts both independent jobs.
combined = tomllib.loads((full.parent / "expiring-checks" / manifest).read_text())
check.assertEqual(set(combined["tools"]), {"http:chrono-host-bootstrap", "http:chrono-harness"})
with tempfile.TemporaryDirectory() as mock_directory:
    tools = Path(mock_directory)
    for name, expected, status in (
        ("chrono-host-bootstrap", "native-scratch maintain 45", "NATIVE_STATUS"),
        ("chrono-harness", f"retention --host-root . --request {request}", "REPORT_STATUS"),
    ):
        program = tools / name
        program.write_text(
            "#!/bin/sh\n"
            + f'test "$*" = "{expected}" || exit 98\n'
            + f'echo "{name}"\nexit "${status}"\n'
        )
        program.chmod(0o700)
    for native_status, report_status, expected in ((0, 0, 0), (7, 0, 7), (0, 9, 9), (7, 9, 9)):
        result = subprocess.run(
            ["/bin/sh", "-ec", combined["tasks"]["harness-maintain-checks"]["run"]],
            env={**os.environ, "PATH": mock_directory, "NATIVE_STATUS": str(native_status),
                 "REPORT_STATUS": str(report_status)},
            capture_output=True, text=True,
        )
        check.assertEqual((result.returncode, result.stdout, result.stderr), (
            expected, "chrono-harness\n", "chrono-host-bootstrap\n"
        ))
check.assertFalse((retention_host / policy).exists())
template_policy = json.loads((retention_host / default_policy).read_bytes())
check.assertEqual(template_policy["max_lifetime_seconds"], 86400)
check.assertEqual(template_policy["producers"]["check-original"], [".chrono-harness/state/"])
setup_recipe = tomllib.loads((retention_host / ".chrono-harness/retention-setup/mise.toml").read_text())
check.assertEqual(set(setup_recipe["tools"]), {"http:chrono-retention-setup"})
check.assertEqual(set(setup_recipe["tools"]["http:chrono-retention-setup"]["platforms"]), {"linux-x64", "macos-arm64"})
check.assertEqual(retention_config["tasks"]["harness-setup"]["run"], [
    "sh .chrono-harness/install-tools.sh",
    "mise -C .chrono-harness/retention-setup exec http:chrono-retention-setup -- "
    f"chrono-retention-setup retention --host-root ../.. --install-default {default_policy}",
])
retained = full.parent / "retained-release"
rendered = {path.relative_to(retained).as_posix() for path in retained.rglob("*") if path.is_file() or path.is_symlink()}
registered = {row["path"] for row in json.loads((retained / ".chrono-harness/FILEMAP.json").read_text())["files"]}
# The runner creates the host-owned file during setup, after Copier renders these inputs.
check.assertEqual(rendered | {policy.as_posix()}, registered)
check.assertFalse((retained / policy).exists())
check.assertFalse((empty / manifest).exists())
config = tomllib.loads((selected / manifest).read_text())
check.assertEqual(set(config["tools"]), {"http:chrono-pr"})
check.assertEqual(json.loads((selected / ".chrono-harness/pr.json").read_text())["base"], "dev")
check.assertTrue((selected / ".github/workflows/harness-check.yml").is_file())
check.assertEqual(config["tasks"]["harness-check"]["run"], "python3 check.py")

component_ci = full.parent / "component-ci"
component_workflow = (component_ci / ".github/workflows/harness-check.yml").read_text()
check.assertIn('uses: chrono-harness/chrono-harness-instructions@5be1e4d3869bc6541885f4fbb55cbb069c73a58d', component_workflow)
check.assertIn('uses: chrono-harness/chrono-harness-ci@499502d09a8b8bb5e675450e6b79bf6821980d52', component_workflow)
check.assertNotIn('uses: chrono-harness/chrono-harness-pr@', component_workflow)
action_tools = next(line.strip() for line in component_workflow.splitlines() if "ACTION_TOOLS:" in line)
check.assertEqual(set(json.loads(action_tools.split(": ", 1)[1].strip("'"))), {
    "http:chrono-ci", "http:chrono-instructions",
})
check.assertLess(component_workflow.index(">> \"$GITHUB_ENV\""), component_workflow.index("install-tools.sh"))
component_updates = (component_ci / dependabot).read_text()
check.assertIn('chrono-ci:\n        patterns:\n        - chrono-harness/chrono-harness-ci', component_updates)
check.assertIn('chrono-instructions:\n        patterns:\n        - chrono-harness/chrono-harness-instructions', component_updates)
check.assertNotIn('chrono-pr:', component_updates)

# The native checker is an operation in the selected plan, using the same pinned
# judge as the generated registration profile. A custom host owns its own plan.
rust_host = full.parent / "rust-contracts"
custom_host = full.parent / "custom-rust-contracts"
operation = "validate.rust-contracts"
config_path = ".chrono-harness/config.json"
for host, enabled in ((full, False), (rust_host, True)):
    actions = json.loads((host / ".chrono-harness/projects.json").read_bytes())["scripts"][1]["actions"]
    inventory = json.loads((host / ".chrono-harness/FILEMAP.json").read_bytes())
    plan = inventory["execution_plans"]["test:host-installation"]["operations"]
    check.assertEqual(operation in plan, enabled)
    check.assertEqual("rust-contracts" in actions, enabled)
    if enabled:
        check.assertEqual(actions["rust-contracts"], {
            "operation": operation, "tool": "chrono-judge-registration",
            "argv": ["rust-contracts", config_path],
        })
        command = "chrono-judge-registration"
        pin = tomllib.loads((host / manifest).read_text())["tools"]["http:" + command]
        check.assertRegex(pin["version"], r"^[0-9]+\.[0-9]+\.[0-9]+$")
        runner = tomllib.loads((host / manifest).read_text())["tools"]["http:chrono-harness"]
        check.assertGreaterEqual(tuple(map(int, runner["version"].split("."))), (0, 1, 35))
        entry = json.loads((host / config_path).read_bytes())
        for platform, mise_platform in (("linux-x86_64", "linux-x64"), ("macos-aarch64", "macos-arm64")):
            profile = json.loads((host / entry["platforms"][platform]).read_bytes())
            check.assertEqual(profile["runner"]["version"], runner["version"])
            check.assertEqual("sha256:" + profile["runner"]["sha256"], runner["platforms"][mise_platform]["checksum"])
            registry = json.loads((host / profile["registries"]["judges"]).read_bytes())
            judge = next(row for row in registry["judges"] if row["id"] == "registration")
            artifact = next(row for row in profile["environment"]["inputs"] if row["id"] == command)
            check.assertEqual(judge["version"], pin["version"])
            check.assertEqual(judge["sha256"], artifact["sha256"])
            check.assertEqual("sha256:" + judge["sha256"], pin["platforms"][mise_platform]["checksum"])
            binding = next(b for b in profile["input_closure"]["bindings"] if b["id"] == "verify-host-installation")
            check.assertIn("input:chrono-judge-registration", binding["inputs"])
        adapter = next(f for f in inventory["files"] if f["path"] == ".chrono-harness/ci/host_adapters.rs")
        check.assertEqual((adapter["owner"], adapter["surface"]), ("host-installation", "test"))
        check.assertEqual(adapter["verification"]["roots"][0]["operation"], "verify.host-adapters")
    check.assertEqual("#rust-contracts" in (host / "AGENTS.md").read_text(), enabled)

custom_tools = tomllib.loads((custom_host / manifest).read_text())["tools"]
check.assertTrue({"http:chrono-judge-registration", "http:verus"}.issubset(custom_tools))
check.assertFalse((custom_host / ".github/workflows/harness-check.yml").exists())
check.assertIn('["rust-contracts", ".chrono-harness/config.json", "UNIT"]', (custom_host / ".chrono-harness/USAGE.md").read_text())


def rule_block(text):
    _, begin, remaining = text.partition("<!-- chrono-instructions:begin -->")
    block, end, _ = remaining.partition("<!-- chrono-instructions:end -->")
    check.assertTrue(begin and end)
    return block


for host in (empty, selected, full):
    check.assertEqual((host / "AGENTS.md").readlink(), Path("CLAUDE.md"))
    check.assertTrue((host / "CLAUDE.md").is_file())
    guide = (host / "AGENTS.md").read_text()
    check.assertEqual(guide, (host / "CLAUDE.md").read_text())
    check.assertIn("https://github.com/chrono-harness/chrono-harness-main", guide)
    if host == full:
        check.assertEqual(json.loads((host / ".chrono-harness/rules.json").read_text()), {"mode": "all"})
        check.assertTrue("## job.wait" in guide and "## artifact.cleanup" in guide)
        for rendered, filename in ((chinese, "published-rules.json"), (full, "published-rules.en.json")):
            feed = json.loads((Path(".chrono-harness") / filename).read_text())
            expected_rules = "".join(f"\n## {r['id']}\n\n{r['text']}\n" for r in feed["rules"])
            actual = rule_block((rendered / "CLAUDE.md").read_text()).strip()
            check.assertEqual(actual, (feed["notice"] + "\n" + expected_rules).strip())
        check.assertFalse((host / ".chrono-harness/published-rules.json").exists())
        check.assertNotIn("published_instruction_feeds", (host / ".chrono-harness/template-answers.yml").read_text())
        check.assertTrue((host / "docs/licenses/trureturing-Apache-2.0.txt").is_file())
    else:
        check.assertFalse((host / ".chrono-harness/rules.json").exists())
        check.assertNotIn("## job.wait", guide)
        check.assertFalse((host / "docs/licenses/trureturing-Apache-2.0.txt").exists())
    check.assertFalse((host / ".chrono-harness/instructions").exists())
    usage = (host / ".chrono-harness/USAGE.md").read_text()
    check.assertIn(".chrono-harness/USAGE.md", guide)
    check.assertEqual("Refresh the root guide" in usage, host == full)
    if host == selected:
        check.assertIn("mise exec -- chrono-pr pr-reminders", usage)

expected = ['http:chrono-cache', 'http:chrono-ci', 'http:chrono-diagnostics', 'http:chrono-distribution', 'http:chrono-harness', 'http:chrono-host-bootstrap', 'http:chrono-host-release', 'http:chrono-inputs', 'http:chrono-instructions', 'http:chrono-judge-ci', 'http:chrono-judge-cost', 'http:chrono-judge-filemap', 'http:chrono-judge-mixed', 'http:chrono-judge-projects', 'http:chrono-judge-registration', 'http:chrono-judge-routes', 'http:chrono-judge-workflow', 'http:chrono-pr', 'http:chrono-test-git', 'http:chrono-test-git-profile', 'http:chrono-worktree', 'http:verus']
# A parentless default host must register every rendered path, including its guide alias.
entry = json.loads((full / ".chrono-harness/config.json").read_text())
check.assertEqual(set(entry["platforms"]), {"linux-x86_64", "macos-aarch64"})
manifest_tools = tomllib.loads((full / manifest).read_text())["tools"]
for platform, mise_platform in (("linux-x86_64", "linux-x64"), ("macos-aarch64", "macos-arm64")):
    path = entry["platforms"][platform]
    profile = json.loads((full / path).read_text())
    registry = json.loads((full / profile["registries"]["judges"]).read_text())
    judges = registry["judges"]
    check.assertEqual(registry["migration_validator"], "workflow")
    validator = next(row for row in judges if row["id"] == registry["migration_validator"])
    check.assertTrue({"routes", "projects"} <= set(validator["after"]))
    check.assertEqual({row["id"] for row in judges},
                      {"registration", "filemap", "projects", "routes", "cost", "mixed", "workflow"})
    inventory = json.loads((full / profile["canonical_check"]["initial_profile"]).read_text())
    check.assertTrue(inventory["policy"]["units"])
    check.assertEqual(inventory["policy"]["registration_config"], ".chrono-harness/config.json")
    check.assertEqual(inventory["policy"]["facts_config"], ".chrono-harness/config.json")
    for program, digest in [(j["executable"], j["sha256"]) for j in judges] + [(profile["runner"]["path"], profile["runner"]["sha256"])]:
        checksum = manifest_tools["http:" + Path(program).name]["platforms"][mise_platform]["checksum"]
        check.assertEqual("sha256:" + digest, checksum)
    rendered_registry = json.loads((full / profile["registries"]["filemap"]).read_text())
    platform_edges, = (item["edges"] for item in rendered_registry["configuration_edges"]["configurations"]
                       if item["config"] == path)
    required = {(source, binding["consumer"], "runtime-input") for binding in profile["input_closure"]["bindings"]
                for source in binding["inputs"]}
    check.assertCountEqual([(edge["from"], edge["to"], edge["kind"]) for edge in platform_edges], required)
registered = {row["path"]: row for row in rendered_registry["files"]}
rendered_paths = {p.relative_to(full).as_posix() for p in full.rglob("*") if p.is_file() or p.is_symlink()}
check.assertEqual(set(registered), rendered_paths)
check.assertEqual(registered["AGENTS.md"]["symlink"], "CLAUDE.md")
check.assertEqual({row["verification"]["role"] for row in registered.values()}, {"data", "program"})
check.assertFalse((selected / ".chrono-harness/config.json").exists())

default_config = tomllib.loads((full / manifest).read_text())
check.assertEqual(default_config["tasks"]["harness-setup"]["run"], [
    "sh .chrono-harness/install-tools.sh", "mise exec -- chrono-instructions sync-rules --host-root ."
])
check.assertEqual(config["tasks"]["harness-setup"]["run"], "sh .chrono-harness/install-tools.sh")
default_tools = default_config["tools"].copy()
check.assertEqual(default_tools, tomllib.loads(manifest.read_text())["tools"])
check.assertEqual(default_tools.pop("rust"), {"version": "1.95.0", "profile": "minimal"})
check.assertEqual(set(default_tools), set(expected))
for tool in default_tools.values():
    check.assertEqual(set(tool["platforms"]), {"linux-x64", "macos-arm64"})

for name, expected_tools in (
    ("verus", {"rust", "http:verus"}),
    ("judge-ci-verus", set(tomllib.loads((judge_ci / manifest).read_text())["tools"]) | {"rust", "http:verus"}),
):
    rendered = full.parent / name
    dependencies = tomllib.loads((rendered / manifest).read_text())["tools"]
    check.assertEqual(set(dependencies), expected_tools)
    for tool, value in dependencies.items():
        check.assertEqual(value, default_config["tools"][tool])
    check.assertNotIn("tool_dependencies:", (rendered / ".chrono-harness/template-answers.yml").read_text())

check.assertIn("业务源码位于 src/。", (selected / "AGENTS.md").read_text())
for host, commands in [
    (full.parent / "cache", {"chrono-cache", "chrono-harness"}),
    (full.parent / "registration", {"chrono-judge-registration", "chrono-judge-routes", "chrono-harness"}),
    (diagnostics, {"chrono-diagnostics"}),
    (test_git, {"chrono-test-git", "chrono-test-git-profile"}),
    (worktree, {"chrono-worktree"}),
    (bootstrap, {"chrono-harness", "chrono-host-bootstrap", "chrono-judge-registration"}),
    (release, {"chrono-harness", "chrono-host-release", "chrono-host-bootstrap", "chrono-judge-registration"}),
    (inputs, {"chrono-harness", "chrono-inputs", "chrono-judge-registration", "chrono-judge-routes", "chrono-judge-filemap", "chrono-judge-mixed"}),
    (workflow, {"chrono-harness", "chrono-judge-workflow", "chrono-judge-projects", "chrono-judge-routes", "chrono-judge-registration"}),
    (projects, {"chrono-harness", "chrono-judge-projects", "chrono-judge-filemap", "chrono-judge-routes", "chrono-judge-registration"}),
    (judge_ci, {"chrono-harness", "chrono-judge-ci", "chrono-judge-projects", "chrono-judge-filemap", "chrono-judge-routes", "chrono-judge-mixed", "chrono-judge-registration"}),
    (mixed, {"chrono-harness", "chrono-judge-mixed", "chrono-judge-registration"}),
    (filemap, {"chrono-harness", "chrono-judge-filemap", "chrono-judge-mixed", "chrono-judge-registration"}),
    (routes, {"chrono-harness", "chrono-judge-routes", "chrono-judge-filemap", "chrono-judge-registration"}),
    (cost, {"chrono-harness", "chrono-judge-cost", "chrono-judge-filemap", "chrono-judge-registration"}),
]:
    check.assertEqual((host / "AGENTS.md").read_text().splitlines()[0], "# chrono-harness/chrono-harness-copier project guide")
    check.assertEqual((host / ".chrono-harness/USAGE.md").read_text().splitlines()[0], "# chrono-harness/chrono-harness-copier tool guide")
    check.assertFalse((host / ".chrono-harness/pr.json").exists())
    tools = tomllib.loads((host / manifest).read_text())["tools"]
    check.assertEqual(set(tools), {"http:" + command for command in commands})
    for name, declaration in tools.items():
        check.assertEqual(declaration, default_tools[name])
