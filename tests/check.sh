#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ ${1:-} != --managed-scratch && ${GITHUB_ACTIONS:-} != true ]] && [[ -d .git && ! -L .git && ! -L target && ! -L target/native-checks && ! -L copier-renders ]]; then
  exec chrono-host-bootstrap native-scratch run bash ./tests/check.sh --managed-scratch
fi
copier_requirements="$PWD/tests/requirements.txt"
copier() {
  uv run --no-project --python ">=3.11" --with-requirements "$copier_requirements" -- copier "$@"
}

if [[ ${1:-} == --managed-scratch ]]; then
  stage=${CHRONO_NATIVE_SCRATCH:?missing managed render directory}
else
  stage_parent=${TMPDIR:-/tmp}
  if [[ ${GITHUB_ACTIONS:-} == true && -n ${RUNNER_TEMP:-} ]]; then
    stage_parent=$RUNNER_TEMP
  elif [[ -f .git ]] && git_dir=$(git rev-parse --absolute-git-dir 2>/dev/null) && [[ -f "$git_dir/commondir" && ! -L copier-renders ]]; then
    stage_parent=$PWD/copier-renders
    mkdir -p -- "$stage_parent"
  fi
  stage_parent=$(cd -- "$stage_parent" && pwd -P)
  stage=$(mktemp -d "$stage_parent/copier-check.XXXXXXXX")
  trap 'rm -rf -- "$stage"' EXIT
fi
# Prove and compile the entire decision crate with the pinned mise tools, then compare
# its output to the fragment the actual render consumes.
export COPIER203_OBSERVATION="$stage"
compiler_arguments=(--compile)
cat > "$stage/trace-cc" <<'LINKER'
#!/bin/sh
trace=$(mktemp "$COPIER203_OBSERVATION/link-trace.XXXXXXXX")
printf '%s\n' "$@" > "$trace.argv"
case "$(uname -s)" in
  Darwin) flag=-Wl,-t ;;
  Linux) flag=-Wl,--trace ;;
esac
/usr/bin/cc "$flag" "$@" > "$trace" 2>&1
status=$?
cat "$trace" >&2
exit "$status"
LINKER
chmod 700 "$stage/trace-cc"
compiler_arguments+=(-C "linker=$stage/trace-cc")
export RUSTC_LOG=rustc_codegen_ssa::back::link=info
MISE_EXEC_AUTO_INSTALL=false mise exec -- verus --no-cheating --no-external-by-default "${compiler_arguments[@]}" --edition=2021 \
  -o "$stage/install-target" verification/install_target.rs 2>"$stage/product-link.log" || { code=$?; cat "$stage/product-link.log" >&2; exit "$code"; }
unset RUSTC_LOG
python3 - "$stage/product-link.log" <<'OBSERVE'
import hashlib
import json
from pathlib import Path
import os
import re
import shlex
import shutil
import subprocess
import sys

def command(*args):
    return subprocess.check_output(args, text=True).strip()

def observe(path):
    path = Path(path).absolute()
    if not path.is_file():
        print(json.dumps({"missing": str(path)}))
        return
    links = []
    resolved = Path(path.anchor)
    for part in path.parts[1:]:
        resolved = resolved / part
        while resolved.is_symlink():
            target = os.readlink(resolved)
            links.append([str(resolved), target])
            resolved = Path(os.path.normpath(resolved.parent / target))
    with path.open("rb") as f:
        digest = hashlib.sha256()
        for block in iter(lambda: f.read(1 << 20), b""):
            digest.update(block)
    print(json.dumps({"path": str(path), "resolved": str(resolved),
                      "links": links, "length": path.stat().st_size, "sha256": digest.hexdigest()}))

paths = set()
sysroot = Path(command("rustc", "--print", "sysroot"))
sdk = Path(command("xcrun", "--show-sdk-path")) if sys.platform == "darwin" else None
system_libraries = set()
link_commands = 0
for log in sys.argv[1:]:
    for line in Path(log).read_text().splitlines():
        if "rustc_codegen_ssa::back::link " not in line or "-o" not in line:
            continue
        argv = shlex.split(line)
        link_commands += 1
        for index, arg in enumerate(argv):
            if arg.startswith(str(sysroot) + "/") and Path(arg).is_file():
                paths.add(arg)
            if arg.startswith("-l") and len(arg) > 2:
                system_libraries.add(arg[2:])
            if arg == "-isysroot":
                sdk = Path(argv[index + 1])
trace_dir = Path(sys.argv[1]).parent
argfiles = list(trace_dir.glob("link-trace.*.argv"))
print(json.dumps({"actual_driver_count":len(argfiles)}))
for argfile in argfiles:
    args = argfile.read_text().splitlines()
    for index, arg in enumerate(args):
        if arg.startswith(str(sysroot) + "/") and Path(arg).is_file():
            paths.add(arg)
        if arg.startswith("-l") and len(arg) > 2:
            system_libraries.add(arg[2:])
        if arg == "-l" and index + 1 < len(args):
            system_libraries.add(args[index+1])
        if arg == "-isysroot" and index + 1 < len(args):
            sdk = Path(args[index+1])
    for raw in argfile.with_suffix("").read_text().splitlines():
        absolute = Path(raw.strip().split("(", 1)[0])
        if absolute.is_absolute() and absolute.is_file() and not str(absolute).startswith(str(trace_dir)+"/"):
            paths.add(str(absolute))
print(json.dumps({"link_commands": link_commands, "sysroot": str(sysroot),
                  "sdk": str(sdk), "libraries": sorted(system_libraries)}))
if sdk:
    for tool in ("cc", "clang", "ld", "ar"):
        paths.add(command("xcrun", "--find", tool))
else:
    trace_dir = Path(sys.argv[1]).parent
    traces = list(trace_dir.glob("link-trace.*"))
    print(json.dumps({"actual_link_driver_calls": sum(p.suffix == ".argv" for p in traces)}))
    for trace in traces:
        for line in trace.read_text().splitlines():
            path = Path(line.strip().split("(", 1)[0])
            if path.is_absolute() and path.is_file() and not str(path).startswith(str(Path(sys.argv[1]).parent) + "/"):
                paths.add(os.path.normpath(path))
    for name in ("cc", "ld", "as", "ar"):
        path = shutil.which(name)
        if path:
            paths.add(path)
    paths.add(command("/usr/bin/cc", "-print-prog-name=collect2"))
for tool in ("rustc",):
    paths.add(command("rustup", "which", tool))
for tool in ("bash", "diff", "sed", "grep", "cmp", "shasum", "cut", "mktemp", "git", "jq", "node", "python3", "uv", "mise", "rustup", "rustc", "verus", "chrono-host-bootstrap"):
    path = shutil.which(tool)
    if path:
        paths.add(path)
        if tool in ("bash", "git", "node", "python3", "uv", "mise", "rustup", "rustc", "verus", "chrono-host-bootstrap"):
            p=subprocess.run([path,'--version'],capture_output=True,text=True)
            print(json.dumps({"version_of":tool,"program":path,"exit":p.returncode,"stdout":p.stdout.rstrip()}))
paths.update(("/bin/bash", "/usr/bin/git"))
# The same absolute Git program identifies both macOS host policies.
print(json.dumps({"system_git_version": command("/usr/bin/git", "--version")}))
for name in sorted(system_libraries) if sdk else []:
    path = sdk / "usr/lib" / ("lib" + name + ".tbd")
    paths.add(str(path))
    if path.is_file():
        for install_name in re.findall(r"/usr/lib/system/lib[A-Za-z0-9_+.\-]+[.]dylib", path.read_text()):
            member = sdk / (install_name[1:-len(".dylib")] + ".tbd")
            paths.add(str(member))
for path in sorted(paths):
    observe(path)
OBSERVE
"$stage/install-target" --selection > "$stage/install-policy.sh"
diff -u .chrono-harness/install-policy.sh "$stage/install-policy.sh"
"$stage/install-target" > "$stage/install-target.jinja"
diff -u install-target.jinja "$stage/install-target.jinja"
"$stage/install-target" --render-selection > "$stage/render-selection.jinja"
diff -u render-selection.jinja "$stage/render-selection.jinja"
"$stage/install-target" --self-install-target > "$stage/install-target.sh"
diff -u .chrono-harness/install-target.sh "$stage/install-target.sh"
"$stage/install-target" --delivery > "$stage/delivery_decisions.py"
diff -u .github/delivery_decisions.py "$stage/delivery_decisions.py"
node --test tests/roadmap.test.cjs
PYTHONDONTWRITEBYTECODE=1 python3 tests/test_landed_dependency.py
PYTHONDONTWRITEBYTECODE=1 uv run --no-project --python ">=3.11" python tests/test_publish_pin.py
PYTHONDONTWRITEBYTECODE=1 uv run --no-project --python ">=3.11" --with-requirements .github/requirements.txt python tests/test_release.py
# Copier creates a fresh temporary commit on each render of a dirty template.
compare_renders() {
  diff -r -x template-answers.yml "$1" "$2"
  diff -u <(sed '/^_commit: /d' "$1/.chrono-harness/template-answers.yml") \
    <(sed '/^_commit: /d' "$2/.chrono-harness/template-answers.yml")
}
copier copy --defaults --vcs-ref HEAD -d repository=sample/.github "$PWD" "$stage/default"
copier copy --defaults --vcs-ref HEAD -d repository=sample/.github -d language=zh-CN "$PWD" "$stage/chinese"
grep -Fxq 'repository: sample/.github' "$stage/default/.chrono-harness/template-answers.yml"
grep -Fxq 'run = ".chrono-harness/bin/chrono-harness check"' "$stage/default/.config/mise/conf.d/chrono-harness.toml"
grep -Fq "'.chrono-harness/ci/bootstrap.sh'" "$stage/default/.github/workflows/harness-check.yml"

# Replay the saved answers from an actual default host, changing only its features.
answers=.chrono-harness/template-answers.yml
saved_host="$stage/saved-native-check"
mkdir -p "$saved_host/.chrono-harness"
cp "$stage/default/$answers" "$saved_host/$answers"
for features in '["test-git"]' '["instructions"]' '[]'; do
  if copier copy --defaults --vcs-ref HEAD --answers-file "$answers" -d "features=$features" \
      . "$saved_host" >"$stage/saved-native-check.log" 2>&1; then
    echo "Accepted saved chrono-harness check with features=$features" >&2
    exit 1
  fi
  if ! grep -Fq 'chrono-harness check requires all tools' "$stage/saved-native-check.log"; then
    cat "$stage/saved-native-check.log" >&2
    exit 1
  fi
  cmp "$stage/default/$answers" "$saved_host/$answers"
  test ! -e "$saved_host/.github/workflows/harness-check.yml"
done
copier copy --defaults --overwrite --vcs-ref HEAD --answers-file "$answers" \
  -d 'features=["test-git"]' -d 'check_command=python3 check.py' . "$saved_host"
grep -Fxq 'run = "python3 check.py"' "$saved_host/.config/mise/conf.d/chrono-harness.toml"
grep -Fq 'run: mise run harness-check' "$saved_host/.github/workflows/harness-check.yml"
test ! -e "$saved_host/.chrono-harness/config.json"
copier copy --defaults --overwrite --vcs-ref HEAD --answers-file "$answers" \
  -d 'features=["instructions"]' . "$saved_host"
grep -Fxq 'run = "python3 check.py"' "$saved_host/.config/mise/conf.d/chrono-harness.toml"

empty_answers=(-d 'features=[]' -d repository=chrono-harness/chrono-harness-copier -d 'dependabot_updates=[]' -d github_templates=false -d manage_roadmap=false)
copier copy --defaults --vcs-ref HEAD "${empty_answers[@]}" . "$stage/empty"
copier copy --defaults --vcs-ref HEAD "${empty_answers[@]}" -d registered_check=true . "$stage/empty-data-override"
printf 'defaults:\n  registered_check: true\n' > "$stage/registered-settings.yml"
COPIER_SETTINGS_PATH="$stage/registered-settings.yml" copier copy --defaults --vcs-ref HEAD \
  "${empty_answers[@]}" . "$stage/empty-settings-override"
for host in empty-data-override empty-settings-override; do
  compare_renders "$stage/empty" "$stage/$host"
done
copier copy --defaults --vcs-ref HEAD "${empty_answers[@]}" -d registered_check=true \
  -d generate_check=true -d 'check_command=python3 check.py' . "$stage/empty-custom-check"
test -f "$stage/empty-custom-check/.chrono-harness/install-tools.sh"
test ! -e "$stage/empty-custom-check/.chrono-harness/FILEMAP.json"
test ! -e "$stage/empty-custom-check/.chrono-harness/ci"
grep -Fq 'run = "python3 check.py"' "$stage/empty-custom-check/.config/mise/conf.d/chrono-harness.toml"
grep -Fq 'run: mise run harness-check' "$stage/empty-custom-check/.github/workflows/harness-check.yml"
copier copy --defaults --vcs-ref HEAD -d repository=sample/.github -d registered_check=true \
  -d generate_check=false . "$stage/no-check"
test ! -e "$stage/no-check/.github/workflows/harness-check.yml"
test ! -e "$stage/no-check/.chrono-harness/FILEMAP.json"
test ! -e "$stage/no-check/.chrono-harness/ci"
test -f "$stage/no-check/.chrono-harness/install-tools.sh"
if grep -Fq '[tasks.harness-check]' "$stage/no-check/.config/mise/conf.d/chrono-harness.toml"; then
  echo 'Generated a check task for generate_check=false' >&2
  exit 1
fi
# Exercise the native update list in existing render cases.
updates='[{"package-ecosystem":"cargo","directories":["/crates/a","/crates/b"],"schedule":{"interval":"daily"},"groups":{"rust":{"patterns":["*"]}}},{"package-ecosystem":"github-actions","directory":"/","schedule":{"interval":"weekly"},"target-branch":"release"}]'
copier copy --defaults --vcs-ref HEAD \
  -d 'features=["pr"]' -d repository=chrono-harness/chrono-harness-copier \
  -d "dependabot_updates=$updates" -d check_landed_dependencies=true -d 'project_guide=业务源码位于 src/。' -d generate_check=true -d registered_check=true -d 'check_command=python3 check.py' . "$stage/selected"
cmp .github/workflows/dependabot-auto-merge.yml "$stage/selected/.github/workflows/dependabot-auto-merge.yml"
copier copy --defaults --vcs-ref HEAD \
  -d 'features=["instructions","ci","pr"]' -d repository=sample/component-ci \
  -d generate_check=true -d 'check_component_actions=["chrono-instructions","chrono-ci"]' \
  -d 'check_command=chrono-instructions rules --host-root .' . "$stage/component-ci"
copier copy --defaults --vcs-ref HEAD \
  -d 'features=[]' -d dev_branch= -d "dependabot_updates=$updates" -d local_check_retention=true "$PWD" "$stage/local-check-retention"
copier copy --defaults --vcs-ref HEAD \
  -d 'features=[]' -d local_check_retention=true \
  -d "dependabot_updates=$updates" -d dependabot_auto_merge=false -d native_check_keep_seconds=45 -d 'expire_local_check_slots=[".chrono-harness/state/collection/check.json",".chrono-harness/state/other/a b.json"]' \
  "$PWD" "$stage/expiring-checks"
if copier copy --defaults --vcs-ref HEAD \
    -d 'features=[]' -d local_check_retention=true \
    -d 'expire_local_check_slots=[".chrono-harness/state/../ci/report.json"]' \
    "$PWD" "$stage/invalid-checks" >"$stage/invalid-checks.log" 2>&1; then
  echo 'accepted a report path outside the state directory' >&2
  exit 1
fi
grep -Fq 'Enter a fixed file path under .chrono-harness/state/' "$stage/invalid-checks.log"
(
  cp -R "$stage/local-check-retention" "$stage/retention-update"
  cd "$stage/retention-update"
  sh .chrono-harness/setup-check-retention.sh
  python3 -c 'import json, unittest; p=json.load(open(".chrono-harness/retention.json")); unittest.TestCase().assertEqual((p["max_lifetime_seconds"], p["producers"]["check-original"]), (86400, [".chrono-harness/state/"]))'
  echo '{"custom":"host-owned"}' >.chrono-harness/retention.json
  sh .chrono-harness/setup-check-retention.sh
  grep -Fxq '{"custom":"host-owned"}' .chrono-harness/retention.json
  for path in retention.json maintain-checks.json setup-check-retention.sh; do
    test ! -e "$stage/empty/.chrono-harness/$path"
  done
)
# Render the self-hosted publisher and both choices of the host release contract.
source_plan=$(cat .chrono-harness/release.json)
binary_plan=$(python3 -c 'import json,sys; p=json.load(sys.stdin); p.update(kind="binary",version_policy="explicit",binary="demo",build="tools/build.sh"); print(json.dumps(p))' < .chrono-harness/release.json)
for kind in copier binary; do
  plan=$source_plan
  if [[ "$kind" == binary ]]; then plan=$binary_plan; fi
  copier copy --defaults --vcs-ref HEAD \
    -d 'features=[]' -d "release_plan=$plan" . "$stage/$kind"
  cmp .github/release/plan.py "$stage/$kind/.github/release/plan.py"
  cmp .github/release/publish.py "$stage/$kind/.github/release/publish.py"
  cmp .github/delivery_decisions.py "$stage/$kind/.github/delivery_decisions.py"
done
# The setup-owned retention policy is part of the combined host's first commit.
copier copy --defaults --vcs-ref HEAD -d repository=sample/retained-release \
  -d local_check_retention=true -d "release_plan=$source_plan" . "$stage/retained-release"
(
  cd "$stage/retained-release"
  sh .chrono-harness/setup-check-retention.sh
  python3 - <<'CHECK_REGISTRY'
import json
from pathlib import Path

paths = {path.as_posix() for path in Path(".").rglob("*") if path.is_file() or path.is_symlink()}
registered = {row["path"] for row in json.loads(Path(".chrono-harness/FILEMAP.json").read_text())["files"]}
if paths != registered:
    raise SystemExit(f"Unregistered: {sorted(paths - registered)}; absent: {sorted(registered - paths)}")
CHECK_REGISTRY
)
# A host can keep roadmap automation while opting out of every locally installed tool.
test ! -e "$stage/copier/.config/mise/conf.d/chrono-harness.toml"
test ! -e "$stage/empty/.chrono-harness/install-tools.sh"
test -f "$stage/default/.chrono-harness/ci/host_adapters.rs"
copier copy --defaults --vcs-ref HEAD \
  -d repository=sample/strict-example -d dev_branch= -d check_os=macos-15 -d required_check="Host check" \
  -d 'strict_host_adapters={"binary":"chrono-example","verus_macro_crate":"chrono_example","ci_tools":["chrono-harness","verus"]}' \
  . "$stage/strict"
for program in .github/roadmap.cjs .chrono-harness/install-tools.sh; do
  digest=$(shasum -a 256 "$stage/strict/$program" | cut -d ' ' -f 1)
  grep -Fq "$digest" "$stage/strict/.chrono-harness/ci/host_adapters.rs"
done
printf 'defaults:\n  install_tools: false\n  registered_check: false\n' > "$stage/copier-settings.yml"
COPIER_SETTINGS_PATH="$stage/copier-settings.yml" copier copy --defaults --vcs-ref HEAD \
  -d repository=sample/.github "$PWD" "$stage/settings-override"
copier copy --defaults --vcs-ref HEAD -d repository=sample/.github -d install_tools=false -d registered_check=false "$PWD" "$stage/data-override"
for host in settings-override data-override; do
  compare_renders "$stage/default" "$stage/$host"
done
digest=$(
  sed -E 's|^(        uses: chrono-harness/chrono-harness-host-release@)[0-9a-f]{40}$|\1PINNED|' \
    "$stage/strict/.github/workflows/issue-roadmap.yml" |
    shasum -a 256 | cut -d ' ' -f 1
)
grep -Fq "$digest" "$stage/strict/.chrono-harness/ci/host_adapters.rs"
grep -Fq 'use chrono_example::verus;' "$stage/strict/.chrono-harness/ci/host_adapters.rs"
grep -Fq 'set -- chrono-harness verus' "$stage/strict/.chrono-harness/ci/host_adapters.rs"
grep -Fq '$RUNNER_TEMP/example-mise.XXXXXXXX' "$stage/strict/.chrono-harness/ci/host_adapters.rs"
grep -Fq 'let selected = true;' "$stage/strict/.chrono-harness/ci/host_adapters.rs"
copier copy --defaults --vcs-ref HEAD \
  -d 'features=[]' -d "dependabot_updates=$updates" -d roadmap_actions_lock=true \
  -d 'strict_host_adapters={"verus_macro_crate":"vstd"}' . "$stage/strict-roadmap-lock"
grep -Fq 'include_str!("../../.github/workflows/actions.lock")' "$stage/strict-roadmap-lock/.chrono-harness/ci/host_adapters.rs"

copier copy --defaults --vcs-ref HEAD \
  -d 'features=["cache"]' -d manage_roadmap=false \
  -d 'strict_host_adapters={"binary":"chrono-example","verus_macro_crate":"chrono_example","ci_tools":["verus"]}' \
  . "$stage/strict-without-instructions"
if grep -Fq 'fn deployed_roadmap' "$stage/strict-without-instructions/.chrono-harness/ci/host_adapters.rs"; then
  echo "Strict adapter references an unselected roadmap" >&2
  exit 1
fi
grep -Fq 'let selected = false;' "$stage/strict-without-instructions/.chrono-harness/ci/host_adapters.rs"
copier copy --defaults --vcs-ref HEAD \
  -d 'features=["test-git"]' -d manage_roadmap=false \
  -d 'strict_host_adapters={"verus_macro_crate":"vstd"}' . "$stage/strict-install"
digest=$(shasum -a 256 "$stage/strict-install/.chrono-harness/install-tools.sh" | cut -d ' ' -f 1)
root="$stage/strict-install/.chrono-harness/ci/host_adapters.rs"
grep -Fq "$digest" "$root"
grep -Fxq "use vstd::prelude::verus;" "$root"
if grep -Eq 'fn (installer|workflow|deployed_roadmap)\(' "$root"; then
  echo "Installation-only adapter references CI, release or roadmap files" >&2
  exit 1
fi
cmp .github/roadmap.cjs "$stage/chinese/.github/roadmap.cjs"
cmp .github/workflows/issue-roadmap.yml "$stage/chinese/.github/workflows/issue-roadmap.yml"
cmp .github/workflows/release.yml "$stage/copier/.github/workflows/release.yml"
grep -q '^  build:' "$stage/binary/.github/workflows/release.yml"
pin_plan=$(python3 -c 'import json,sys; p=json.load(sys.stdin); p["dependabot_pin"]=True; print(json.dumps(p))' <<< "$binary_plan")
copier copy --defaults --vcs-ref HEAD -d 'features=[]' -d "release_plan=$pin_plan" . "$stage/pin-publisher"
cmp .github/release/publish_pin.py "$stage/pin-publisher/.github/release/publish_pin.py"
grep -Fq 'Publish the stable component recipe' "$stage/pin-publisher/.github/workflows/release.yml"
test ! -e "$stage/empty/.github/workflows/release.yml"
test ! -e "$stage/empty/.github/release"
test ! -e "$stage/empty/.github/delivery_decisions.py"
cmp .github/delivery_decisions.py "$stage/selected/.github/delivery_decisions.py"
for tool in instructions cache registration diagnostics host-bootstrap host-release inputs judge-routes judge-cost worktree judge-filemap judge-mixed judge-projects judge-ci judge-workflow test-git verus; do
  copier copy --defaults --vcs-ref HEAD \
    -d repository=chrono-harness/chrono-harness-copier -d "features=[\"$tool\"]" . "$stage/$tool"
done
copier copy --defaults --vcs-ref HEAD \
  -d 'features=["judge-ci","verus"]' . "$stage/judge-ci-verus"
uv run --no-project --python ">=3.11" python tests/check_render.py "$stage/empty" "$stage/selected" "$stage/default" "$stage/diagnostics" "$stage/host-bootstrap" "$stage/host-release" "$stage/inputs" "$stage/judge-routes" "$stage/judge-cost" "$stage/worktree" "$stage/judge-filemap" "$stage/judge-mixed" "$stage/judge-projects" "$stage/judge-ci" "$stage/judge-workflow" "$stage/test-git"

uv run --no-project --python ">=3.11" --with-requirements "$copier_requirements" python tests/check_update.py "$stage"

# Install and update a rendered tool pair entirely through mocked command boundaries.
copier copy --defaults --vcs-ref HEAD \
  -d 'features=["test-git"]' -d tool_install_channels=stable \
  -d 'tool_versions={"chrono-test-git":"v1.2.3","chrono-test-git-profile":"preview"}' . "$stage/install-channels"
uv run --no-project --python ">=3.11" python tests/test_install.py "$stage/install-channels" "$stage/test-git" "$stage/default"

# Exercise the Copier validation path and retain the first reported error.
reject_render() {
  local message=$1
  shift
  if copier copy -d language=zh-CN --defaults --vcs-ref HEAD "$@" . "$stage/rejected" >"$stage/rejected.log" 2>&1; then
    echo "unexpectedly accepted Copier answers: $*" >&2
    exit 1
  fi
  if ! grep -Fq "$message" "$stage/rejected.log"; then
    cat "$stage/rejected.log" >&2
    exit 1
  fi
}
reject_render '请输入 owner/name' -d 'features=["pr"]' -d repository=bad -d tool_install_channels=bad
reject_render '请输入 owner/name' -d repository=sample/.github-extra
reject_render '请输入 owner/name' -d "repository=sample/.github"$'\n'
reject_render '请输入 owner/name' -d "repository=sample/valid-repo"$'\n'
reject_render '需要 pinned、stable、preview 或精确 v 版本标签' -d 'features=[]' -d tool_install_channels=bad -d 'tool_versions=[]'
reject_render '需要工具命令名到精确标签的对象' -d 'features=[]' -d 'tool_versions=[]'
reject_render '需要已选组织工具名和 stable、preview 或精确 v 版本标签' -d 'features=[]' -d 'tool_versions={"chrono-test-git-profile":"preview"}'
reject_render '需要已选组织工具名和 stable、preview 或精确 v 版本标签' -d 'features=["test-git"]' -d 'tool_versions={"chrono-test-git":"pinned"}'
invalid_pin_plan=$(python3 -c 'import json,sys; p=json.load(sys.stdin); p["dependabot_pin"]=True; print(json.dumps(p))' <<< "$source_plan")
reject_render 'dependabot_pin 只适用于二进制发布' -d 'features=[]' -d "release_plan=$invalid_pin_plan"
reject_render '原生检查目录保留秒数必须在 0 到 18446744073709551615 之间' \
  -d native_check_keep_seconds=-1 -d 'expire_local_check_slots={}' -d local_check_retention=true
reject_render '原生检查目录保留秒数必须在 0 到 18446744073709551615 之间' \
  -d native_check_keep_seconds=18446744073709551616
reject_render '报告路径必须是数组' -d local_check_retention=true -d 'expire_local_check_slots={}'
reject_render '每项报告路径都必须是字符串' -d local_check_retention=true \
  -d 'expire_local_check_slots=["invalid","invalid",7]'
reject_render '报告路径必须唯一' -d local_check_retention=true \
  -d 'expire_local_check_slots=["invalid","invalid"]'
reject_render '必须填写 .chrono-harness/state/' -d local_check_retention=true \
  -d 'expire_local_check_slots=[".chrono-harness/state/path[1]"]'
reject_render '请填写 verus_macro_crate' -d native_check_keep_seconds=-1 \
  -d 'strict_host_adapters={"verus_macro_crate":"vstd","binary":"demo"}'
reject_render '请填写有效的发布程序名与非空且唯一的 CI 工具清单' \
  -d 'strict_host_adapters={"verus_macro_crate":"vstd","binary":"demo","ci_tools":["bad","Bad"]}'
reject_render 'CI 工具名只接受小写字母、数字和连字符' \
  -d 'strict_host_adapters={"verus_macro_crate":"vstd","binary":"demo","ci_tools":[{}]}'

copier copy --defaults --vcs-ref HEAD -d 'features=[]' -d local_check_retention=true \
    -d native_check_keep_seconds=18446744073709551615 \
    -d 'expire_local_check_slots=[".chrono-harness/state/A",".chrono-harness/state/a"]' . "$stage/maximum-retention"
grep -Fq 'native-scratch maintain 18446744073709551615' "$stage/maximum-retention/.config/mise/conf.d/chrono-harness.toml"
grep -Fq '".chrono-harness/state/A"' "$stage/maximum-retention/.chrono-harness/maintain-checks.json"
grep -Fq '".chrono-harness/state/a"' "$stage/maximum-retention/.chrono-harness/maintain-checks.json"
