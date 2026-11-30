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
mise exec -- verus --no-cheating --no-external-by-default --compile --edition=2021 \
  -o "$stage/install-target" verification/install_target.rs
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
PYTHONDONTWRITEBYTECODE=1 uv run --no-project --python ">=3.11" python tests/test_adopt_component.py
PYTHONDONTWRITEBYTECODE=1 uv run --no-project --python ">=3.11" --with-requirements .github/requirements.txt python tests/test_release.py
copier copy --defaults --vcs-ref HEAD -d repository=chrono-harness/chrono-harness-copier "$PWD" "$stage/default"
copier copy --defaults --vcs-ref HEAD -d 'features=[]' -d github_templates=false -d manage_roadmap=false . "$stage/empty"
# Exercise the native update list in existing render cases.
updates='[{"package-ecosystem":"cargo","directories":["/crates/a","/crates/b"],"schedule":{"interval":"daily"},"groups":{"rust":{"patterns":["*"]}}},{"package-ecosystem":"github-actions","directory":"/","schedule":{"interval":"weekly"},"target-branch":"release"}]'
copier copy --defaults --vcs-ref HEAD \
  -d 'features=["pr"]' -d repository=chrono-harness/chrono-harness-copier \
  -d "dependabot_updates=$updates" -d check_landed_dependencies=true -d 'project_guide=业务源码位于 src/。' -d generate_check=true -d 'check_command=python3 check.py' . "$stage/selected"
cmp .github/workflows/dependabot-auto-merge.yml "$stage/selected/.github/workflows/dependabot-auto-merge.yml"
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
grep -Fq '必须填写 .chrono-harness/state/' "$stage/invalid-checks.log"
(
  cp -R "$stage/local-check-retention" "$stage/retention-update"
  cd "$stage/retention-update"
  sh .chrono-harness/setup-check-retention.sh
  python3 -c 'import json; p=json.load(open(".chrono-harness/retention.json")); assert p["max_lifetime_seconds"] == 86400 and p["producers"]["check-original"] == [".chrono-harness/state/"]'
  echo '{"custom":"host-owned"}' >.chrono-harness/retention.json
  sh .chrono-harness/setup-check-retention.sh
  git init -qb dev
  git add .
  git -c user.name=Copier -c user.email=copier@example.invalid commit -qm "Host with its own policy"
  copier update --defaults --vcs-ref HEAD \
    --answers-file .chrono-harness/template-answers.yml -d local_check_retention=false
  grep -Fxq '{"custom":"host-owned"}' .chrono-harness/retention.json
  test ! -e .chrono-harness/maintain-checks.json
  test ! -e .chrono-harness/setup-check-retention.sh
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
  cmp .github/release/component_update.py "$stage/$kind/.github/release/component_update.py"
  cmp .github/delivery_decisions.py "$stage/$kind/.github/delivery_decisions.py"
done
# A host can keep roadmap automation while opting out of every locally installed tool.
test ! -e "$stage/copier/.config/mise/conf.d/chrono-harness.toml"
test ! -e "$stage/default/.chrono-harness/ci/host_adapters.rs"
copier copy --defaults --vcs-ref HEAD \
  -d repository=sample/strict-example \
  -d 'strict_host_adapters={"binary":"chrono-example","verus_macro_crate":"chrono_example","ci_tools":["chrono-harness","verus"]}' \
  . "$stage/strict"
for program in .github/roadmap.cjs .github/workflows/issue-roadmap.yml .chrono-harness/install-tools.sh; do
  digest=$(shasum -a 256 "$stage/strict/$program" | cut -d ' ' -f 1)
  grep -Fq "$digest" "$stage/strict/.chrono-harness/ci/host_adapters.rs"
done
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
cmp .github/roadmap.cjs "$stage/copier/.github/roadmap.cjs"
cmp .github/workflows/issue-roadmap.yml "$stage/copier/.github/workflows/issue-roadmap.yml"
cmp .github/workflows/release.yml "$stage/copier/.github/workflows/release.yml"
grep -q '^  build:' "$stage/binary/.github/workflows/release.yml"
adoption_plan=$(python3 -c 'import json,sys; p=json.load(sys.stdin); p["consumer"]["update"]=["preview","stable"]; print(json.dumps(p))' <<< "$binary_plan")
copier copy --defaults --vcs-ref HEAD \
  -d 'features=[]' -d "release_plan=$adoption_plan" . "$stage/adoption-publisher"
adoption_workflow="$stage/adoption-publisher/.github/workflows/release.yml"
for workflow in "$stage"/{copier,binary}/.github/workflows/release.yml; do
  if grep -Fq 'Open the downstream update PR' "$workflow"; then
    echo "Unexpected adoption job in $workflow" >&2
    exit 1
  fi
done
grep -Fq 'needs: [source, publish]' "$adoption_workflow"
grep -Fq "needs.publish.result == 'success' && contains(fromJSON('[\"preview\", \"stable\"]'), needs.source.outputs.mode)" "$adoption_workflow"
grep -Fq 'ref: ${{ github.workflow_sha }}' "$adoption_workflow"
grep -Fq 'GH_TOKEN: ${{ secrets.CHRONO_HARNESS_ADOPTION_TOKEN }}' "$adoption_workflow"
grep -Fq -- '--source-repo "$SOURCE_REPO" --source-sha "$SOURCE_SHA" --tag "$TAG" --channel "$CHANNEL"' "$adoption_workflow"
grep -Fq '"update": [' "$stage/adoption-publisher/.chrono-harness/release.json"
test ! -e "$stage/empty/.github/workflows/release.yml"
test ! -e "$stage/empty/.github/release"
test ! -e "$stage/empty/.github/delivery_decisions.py"
cmp .github/delivery_decisions.py "$stage/selected/.github/delivery_decisions.py"
for tool in cache registration diagnostics host-bootstrap host-release inputs judge-routes judge-cost worktree judge-filemap judge-mixed judge-projects judge-ci judge-workflow test-git verus; do
  copier copy --defaults --vcs-ref HEAD \
    -d repository=chrono-harness/chrono-harness-copier -d "features=[\"$tool\"]" . "$stage/$tool"
done
copier copy --defaults --vcs-ref HEAD \
  -d 'features=["judge-ci","verus"]' . "$stage/judge-ci-verus"
uv run --no-project --python ">=3.11" python tests/check_render.py "$stage/empty" "$stage/selected" "$stage/default" "$stage/diagnostics" "$stage/host-bootstrap" "$stage/host-release" "$stage/inputs" "$stage/judge-routes" "$stage/judge-cost" "$stage/worktree" "$stage/judge-filemap" "$stage/judge-mixed" "$stage/judge-projects" "$stage/judge-ci" "$stage/judge-workflow" "$stage/test-git"

# Install and update a rendered tool pair entirely through mocked command boundaries.
copier copy --defaults --vcs-ref HEAD \
  -d 'features=["test-git"]' -d tool_install_channels=stable \
  -d 'tool_versions={"chrono-test-git":"v1.2.3","chrono-test-git-profile":"preview"}' . "$stage/install-channels"
uv run --no-project --python ">=3.11" python tests/test_install.py "$stage/install-channels" "$stage/test-git"

# Exercise the Copier validation path and retain the first reported error.
reject_render() {
  local message=$1
  shift
  if copier copy --defaults --vcs-ref HEAD "$@" . "$stage/rejected" >"$stage/rejected.log" 2>&1; then
    echo "unexpectedly accepted Copier answers: $*" >&2
    exit 1
  fi
  if ! grep -Fq "$message" "$stage/rejected.log"; then
    cat "$stage/rejected.log" >&2
    exit 1
  fi
}
reject_render '请输入 owner/name' -d 'features=["pr"]' -d repository=bad -d tool_install_channels=bad
reject_render '需要 pinned、stable、preview 或精确 v 版本标签' -d 'features=[]' -d tool_install_channels=bad -d 'tool_versions=[]'
reject_render '需要工具命令名到精确标签的对象' -d 'features=[]' -d 'tool_versions=[]'
reject_render '需要已选组织工具名和 stable、preview 或精确 v 版本标签' -d 'features=[]' -d 'tool_versions={"chrono-test-git-profile":"preview"}'
reject_render '需要已选组织工具名和 stable、preview 或精确 v 版本标签' -d 'features=["test-git"]' -d 'tool_versions={"chrono-test-git":"pinned"}'
invalid_adoption_plan=$(python3 -c 'import json,sys; p=json.load(sys.stdin); p["consumer"]["update"]=["stable","stable"]; print(json.dumps(p))' <<< "$binary_plan")
reject_render 'consumer.update 只适用于二进制发布' -d 'features=[]' -d "release_plan=$invalid_adoption_plan"
invalid_adoption_plan=$(python3 -c 'import json,sys; p=json.load(sys.stdin); p["consumer"]["update"]=["stable"]; print(json.dumps(p))' <<< "$source_plan")
reject_render 'consumer.update 只适用于二进制发布' -d 'features=[]' -d "release_plan=$invalid_adoption_plan"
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


# Exercise a real host that edits its guide and later changes its tool choices.
(
  cd "$stage/default"
  git init -q -b dev
  echo '保留这条宿主指令。' >> CLAUDE.md
  record_host() {
    git add .
    git -c user.name=Copier -c user.email=copier@example.invalid commit -qm 'Record local host inputs'
  }
  record_host
  for choice in '["test-git"]' '[]' '["instructions"]'; do
    copier update --defaults --vcs-ref HEAD \
      --answers-file .chrono-harness/template-answers.yml -d "features=$choice"
    echo "Verify tool choice $choice"
    if [[ -n "$(git ls-files --unmerged)" ]]; then
      git diff --cc -- CLAUDE.md
      git ls-files --unmerged
      exit 1
    fi
    grep -Fxq '保留这条宿主指令。' AGENTS.md
    if [[ "$choice" = '[]' ]]; then
      test ! -f docs/licenses/trureturing-Apache-2.0.txt
      if grep -Fq '<!-- chrono-instructions:begin -->' CLAUDE.md; then exit 1; fi
      test ! -e .chrono-harness/install-tools.sh
      test ! -e .config/mise/conf.d/selected-chrono-harness.toml
    elif [[ "$choice" = '["test-git"]' ]]; then
      grep -Fq 'http:chrono-test-git-profile' .config/mise/conf.d/chrono-harness.toml
      grep -Fq 'chrono-test-git-profile chrono-harness/chrono-harness-test-git pinned' .chrono-harness/install-tools.sh
      test ! -e .chrono-harness/pr.json
    else
      test -f docs/licenses/trureturing-Apache-2.0.txt
      grep -Fxq '## job.wait' CLAUDE.md
    fi
    record_host
  done
)
