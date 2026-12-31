# Chrono Harness for Copier

[简体中文](README.zh-CN.md) · [Contributor guide](.chrono-harness/USAGE.md) · [Implementation and verification](docs/template-implementation.md) · [Requirements](spec/catalog.json)

Add selected Chrono Harness components to an existing Git project and keep local customizations when updating. For a new repository, use the [GitHub template](https://github.com/chrono-harness/chrono-harness-template/generate). The [component index](https://github.com/chrono-harness/chrono-harness-main) lists projects, owners and examples.

[Setup](#add-the-template) · [Updates](#update-tools-or-the-template) · [Tool reference](#tools-and-checks) · [GitHub](#github-collaboration) · [Releases](#automatic-releases) · [Recovery](#recover-a-missing-dependency-check)

## Add the template

Install Git, uv and mise on Linux x86_64 or macOS arm64. From your project root, run the following commands.

```sh
uvx --from copier==9.19.1 copier copy gh:chrono-harness/chrono-harness-copier .
mise trust
mise run harness-setup
```

Copier selects the latest stable template. Use `--vcs-ref <tag>` to request a specific stable release or preview. Choose English (default) or 简体中文. In scripts, pass `-d language=zh-CN`. Press Space to deselect any or all tools and Enter to confirm. If you select `pr`, enter the GitHub repository as `owner/name`. You can supply project-specific instructions in their original language.

Open `AGENTS.md` and `.chrono-harness/USAGE.md` and verify installed versions with `mise current`. Commit the generated files with `.chrono-harness/template-answers.yml`, which records the version, language and choices. English projects have Chinese `*.zh-CN.*` siblings for usage, four issue forms and the PR template. Chinese projects get `*.en.*` siblings. GitHub uses the unsuffixed PR template by default. The alternative is available under `.github/` when composing a PR.

## Update tools or the template

Commit local changes first. Run the following command to reselect tools, then run `mise run harness-setup`. Deselecting a tool removes it from this project's installation manifest. Other projects may still use the shared cache.

```sh
uvx --from copier==9.19.1 copier update --vcs-ref :current: --answers-file .chrono-harness/template-answers.yml
```

To change language at the same version, run the following commands.

```sh
uvx --from copier==9.19.1 copier update --defaults --vcs-ref :current: --answers-file .chrono-harness/template-answers.yml -d language=zh-CN
mise run harness-setup
```

Use `language=en` to switch back. Updates reuse the saved language. On the first upgrade from a version without a language question, select `zh-CN` explicitly to keep Chinese. Replace `:current:` with a release tag to upgrade the template. Review and commit the merged diff. If all tools and business checks are disabled, skip the mise steps.

For an alpha.5 migration, inspect local edits to the old block, catalog, manifest and host context. Move selection to `.chrono-harness/rules.json` and local guidance to `CLAUDE.md`. Verify inheritance before removing migrated inputs and old blocks.

If a customized rule selection conflicts inside `chrono-instructions:begin` and `chrono-instructions:end`, run setup to rebuild the block from the host selection. Merge any outside edits by hand, confirm local guidance survived, then use `git add -- CLAUDE.md` to record resolution.

## Tools and checks

All installable components and Verus are selected by default. mise verifies release SHA-256 values and installs outside the working tree. The generated project contains no compiled tools. Verus pulls in the paired Rust 1.100.1. `test-git` supplies `chrono-test-git` and `chrono-test-git-profile`. The [dependency table](copier.yml) records the exact commands for each selection.

| Selection | What it installs or needs |
| --- | --- |
| `cache` | The runner restores caches, probes commands and retains original evidence. |
| `skills` | [Chrono Skills](https://github.com/chrono-harness/chrono-harness-skills) generates and checks SKILL.md from a trusted Rust policy and a Markdown template. It requires `rust_contracts=true` and installs registration, runner, routes, Rust and Verus. |
| `worktree`, `diagnostics` | Worktree alone creates, maintains and cleans worktrees. Add registration for checks that read project registrations. Diagnostics rotates host logs independently. Select it when enabling `.chrono-harness/logging.json` for worktree or inputs. |
| `host-bootstrap`, `host-release` | Both include registration and the runner for compiler outputs, process receipts and registered artifacts. Release adds bootstrap to check original build reports. |
| `judge-mixed` | Runner validates native judge requests. Registration supplies definitions and semantic files at fixed commits. Classification and document path queries can run separately. |
| `judge-filemap` | Runner reads fixed Git endpoints and runs bounded operations. Registration and mixed interpret registrations and changes to select tests. |
| `inputs` | Runner reads fixed Git facts, runs bounded commands and transfers originals. Registration interprets capture and compose with units. Such compose calls also use routes, FILEMAP and mixed. Pair and compose without units can run offline. |
| `registration` | Runner reads fixed commits and records receipts. Routes validates unit assignments. |
| `judge-projects` | Runner, FILEMAP, routes and registration execute operations, read affected nodes, verify plans and receipts and interpret retired tests. |
| `judge-workflow` | Runner verifies sealed requests and process records. Projects, routes and registration read results, check plans and receipts and interpret the fixed registration. |
| `judge-ci`, `ci` | CI alone generates workflows. Add judge-ci for change-based dispatch or collection. It includes runner for endpoint queries, FILEMAP and projects for selection, pairing, plan execution and receipts, plus routes, mixed and registration for scheduling and collection. |
| `judge-routes`, `judge-cost` | Both use runner, FILEMAP and registration. Routes verifies native requests and reads fixed sources, affected scope and retirements. Cost validates requests and reads cost inputs and registrations. |

New projects select `skills` and Rust contracts by default. Updates preserve the previous selection. To enable skills on a host with saved contracts disabled, select `skills` and pass `-d rust_contracts=true` in the same update. Keeping all other features retains the native check and maintenance even when skills is excluded. Custom hosts keep their own plans and register the checks there.

### Select versions and recover installation

Projects created from this template revision default to `tool_install_channels: stable`. Each setup resolves the latest public stable release of each selected Chrono tool. Updates reuse saved choices. Choose `pinned` for the versions in `.config/mise/conf.d/chrono-harness.toml`, `preview` for public previews or an exact `v` tag. With a preview default, `tool_versions` set to `{"chrono-pr":"stable","chrono-diagnostics":"v0.1.0"}` tracks stable PR tools and pins diagnostics. Rust and Verus stay paired. This choice leaves the Copier template revision and fixed CI Action references unchanged.

Run `CHRONO_TOOL_CHANNEL=preview mise run harness-setup` for a one-time override of all selected organization tools. It also accepts `stable` or an exact tag such as `v0.1.0-alpha.3`. Every selected tool must publish that tag for both platforms. Remove the override and rerun setup to restore selection by command, then project default. Branches, tags and detached commits use this same order.

For old `dev` or `all` selections, update with `-d tool_install_channels=preview` or `-d tool_install_channels=stable`. Put previous integration-branch pins in `tool_versions` to use them on all branches.

CI uses `sh .chrono-harness/install-tools.sh`. Setup and CI fetch pinned platform assets with curl and verify them with shasum in private temporary files. Pinned recipes supply URLs and digests. Dynamic selection reads GitHub Releases, checks both platforms and verifies the local SHA-256 before publishing `.chrono-harness/state/tool-selection/versions.toml` atomically. That directory accepts this one regular file for `mise which` and `mise exec`. The tracked recipe downloads from registered repositories using the selected versions.

Missing or truncated final GitHub response headers stop pagination with an error. Missing releases, network errors, manifest publication failures and verification failures preserve the last successful selection. Check the source, platform and digest and rerun setup. Existing dynamic overrides stay active until installation succeeds. A successful return to all pinned recipes removes prior overrides.

### Select shared rules

The template puts your purpose, source paths and check command in `CLAUDE.md`. `AGENTS.md` links to it. With instructions selected, a clone already contains the published default rules. Keep local guidance outside the generated block under Project instructions. Setup refreshes the selected [rules and IDs](https://raw.githubusercontent.com/chrono-harness/chrono-harness-instructions/published-rules/rules.en.json) using curl. Fetch failures return an error and preserve the guide. Disable inheritance to work offline.

| Goal | `.chrono-harness/rules.json` |
| --- | --- |
| Accept all current and future rules | Omit the file or use `{"mode":"all"}` |
| Exclude selected IDs | `{"mode":"all","exclude":["job.wait"]}` |
| Include only listed IDs | `{"mode":"only","include":["artifact.cleanup","job.wait"]}` |
| Disable inheritance | `{"mode":"off"}` |

### Manage check results

Scoped checks register originals for unit and aggregate reports. Select `local_check_retention: true` for runner maintenance. Setup installs the runner and initializes a missing 24-hour policy from the template's pinned runner. Commit that policy. Existing `.chrono-harness/retention.json` windows and producers remain in place. The host-selected runner handles ordinary checks and `mise run harness-maintain-checks`. Keep any dedicated worktree or other maintenance entry already in use. Generated usage explains report references, transferring originals within the window and when cleanup happens. Download-only or stdout-only hosts can disable this option.

For `chrono-host-bootstrap native-scratch run`, set `native_check_keep_seconds: 86400` for a day. The same maintenance task reclaims expired directories after leases end. This option works independently and defaults to 0 (disabled).

To expire the last successful complete local report, put each fixed path once in `expire_local_check_slots`, for example `[".chrono-harness/state/collection/check.json"]`. The default is empty. CI upload, release handover and failure diagnosis consumers manage the reports they need.

The full installation generates `.chrono-harness/FILEMAP.json` and host checks. Commit the first synchronized guide. Register application file dependencies in FILEMAP and actual operations in `.chrono-harness/projects.json`. For a custom check, use `generate_check`, `check_command` and the host platform. Local and GitHub Actions checks run `mise run harness-check`. Hosts with registered checks can retain their own workflows.

### Give a registered operation its own temporary directory

For a local download and comparison, commit the project script, its file registrations and an action in `.chrono-harness/projects.json`. For example, an existing script's `actions` can include `"download":{"operation":"audit.download","tool":"sh","argv":["tools/check-download.sh"]}`. The host owns the script, inputs and durable results. Worktree requires exactly one committed project or script action with that ID and a registered tool.

Pass `-d 'worktree_operations=["audit.download"]'` to copy or update with all tools, the generated registered check and maintenance enabled. Check the installed Worktree and worker pin for v0.2.2 or later, including after channel overrides. Commit the merged files and rerun setup on the trusted primary. Keep the default `[]` for hosts with custom check commands. Resolve any existing producer or path conflict before use. Never adopt a populated directory.

```sh
env -i PATH="$PWD/.chrono-harness/bin:/usr/bin:/bin" .chrono-harness/bin/chrono-worktree use --operation audit.download
```

Run this from the primary with trusted code, tools and configuration. This invocation supplies only a local search path. Keep credentials and machine identity out of the action and configured environment values. The script must require a nonempty `CHRONO_ARTIFACT_DIRECTORY` matching `TMPDIR` before writing. Download and unpack there, join every reader and save the run ID, source digest and decision separately before returning. A detached reader opening a path has no lease. Ordinary checks and direct script calls do not request this directory.

Inspect the process exit and `artifact_directory.handoff` independently. Each invocation gets a fresh allocation under `.chrono-harness/state/operation-runs/`. The existing two-hour worker considers the **whole allocation** after six hours of inactivity and at least six hours from success, or 24 hours from failure or interrupted allocation. Live leases, pending consumers and uncertain ownership protect it. Inspect the producer receipt under `producer_drains` after maintenance. Stop new runs, transfer required originals and let maintenance drain pending data and metadata before updating with `-d 'worktree_operations=[]'` or downgrading. Removing a registration cannot reclaim old data.

### When a tool needs a minimum version

The generated v4 configuration records each tool's version query. Keep the installation pin and SHA-256 in the recipe. Leave version constraints out of the tool declaration unless a specific operation needs a feature.

For example, if a registered Python operation named `read_manifest` imports `tomllib`, add `"version_requirements": [{"consumer":"read_manifest","feature":"tomllib","minimum":"3.11.0"}]` to that Python tool in each applicable platform configuration. Remove any `expected_version` string from that declaration.

If a plan includes `read_manifest` and Python is below 3.11.0, the check rejects that plan before running its operations. A plan using the same interpreter without `read_manifest` does not inherit this minimum. The check report in `.chrono-harness/state/` retains the observed executable, digest and version output. A failed probe or command still fails the check.

## Migrate an existing Copier source

Hosts using the former chrono-harness-template source can retain choices and local additions. Commit edits, read `_commit` in the answers and compare the Git trees for that tag in both repositories. Set the first line to the saved tag and run in the host.

```sh
tag=v0.1.1
audit=$(mktemp -d)
git -C "$audit" init -q
tree_at() {
  git -C "$audit" fetch --quiet --depth=1 --no-tags "$1" "refs/tags/$tag" &&
    git -C "$audit" rev-parse 'FETCH_HEAD^{tree}'
}
old_tree=$(tree_at https://github.com/chrono-harness/chrono-harness-template.git) &&
new_tree=$(tree_at https://github.com/chrono-harness/chrono-harness-copier.git) &&
test -n "$old_tree" && test "$old_tree" = "$new_tree"
```

Only if the comparison succeeds, change `_src_path` to `gh:chrono-harness/chrono-harness-copier`, keep the tag and other answers and commit that line. Verify the current tag before upgrading.

```sh
uvx --from copier==9.19.1 copier update --defaults --vcs-ref "$tag" --answers-file .chrono-harness/template-answers.yml
```

Review the diff and run host checks. Remove the temporary `$audit` directory after comparison.

## GitHub collaboration

Set `github_templates=false` to retain existing forms. The default generates four types of issue forms and a PR template in both languages.

New hosts check GitHub Actions on weekdays. Customize `dependabot_updates` with native v2 fields including `package-ecosystem`, `directory` or `directories`, `schedule` and `groups`. An empty list disables scheduled updates. An omitted `target-branch` uses `dev_branch`. Leave that answer blank to follow GitHub's current default branch for both updates and auto-merge.

```yaml
dependabot_updates:
  - package-ecosystem: github-actions
    directory: /
    schedule: {interval: weekly}
  - package-ecosystem: cargo
    directories: [/crates/app, /crates/app-tests]
    schedule: {interval: weekly}
```

For weekend releases, set `schedule: {interval: cron, cronjob: "17 22 * * *"}` for the relevant ecosystem to check every day at 22:17 UTC. GitHub's daily schedule covers Monday through Friday. Inspect actual scans, versions and PRs in Dependency graph under Dependabot updates. See the [schedule reference](https://docs.github.com/en/code-security/reference/supply-chain-security/dependabot-options-reference#schedule).

With updates enabled, `dependabot_auto_merge` defaults to true. Enable **Allow auto-merge** in GitHub and register actual PR checks as required on the development branch. GitHub merges eligible same-repository Dependabot PRs after those requirements pass. Set the option to false to merge manually. Generated roadmap and release jobs start with Copier's pinned Host Release installation Action. Each project's Dependabot maintains those pins independently. New projects keep separate PRs for individual Chrono Actions. Developers can still select channels via `tool_versions`.

With automatic merging enabled, set `dependabot_compatible_only=true` to restrict requests to single, verified Dependabot commits updating one direct, stable npm or Cargo dependency within its major version (1 or later). The default is false and keeps the existing policy for all eligible bot PRs. A read-only job uses pinned Dependabot metadata and checks the exact commit, versions and manifest or lockfile paths. Groups, 0.x, prereleases, Actions, maintainer changes and insufficient evidence leave the PR for an agent. Inspect failed metadata requests before retrying. Only the job requesting GitHub auto-merge for the event head needs contents and pull request write access. Neither job checks out the PR. Keep the target branch's required checks enabled. Review pending auto-merge requests when changing policies because the new workflow only governs new requests.

## Issues and milestones

The default `manage_roadmap` workflow maintains **Issues → Milestones**. New or reopened issues keep an existing milestone. Unassigned issues go to the version in `.chrono-harness/release.json` (for example `v0.1.0`), or to Backlog when no version is planned or it has shipped. Maintainers can reassign individual issues. GitHub closes issues referenced by `Closes #123` when the PR reaches the default branch.

Version milestones show actual previews and stable releases. A public stable release with zero open issues closes the milestone. Reopening an issue reopens its milestone. Set `publisher_workflow` to the release workflow's name to receive completion events after publication with the repository token. Run Issue roadmap manually to recompute from current GitHub data. It reads local releases and writes issues and milestones in this repository.

A failed or timed-out release creates a `release-failure` issue keyed by run ID with the commit and original attempt. A successful rerun closes it. For a fix in a later version, reference the incident in the fixing PR.

### Automatic releases

Leave `release_plan` empty to omit publication. Enabling it generates a host-owned workflow and scripts. Set `version`, the development check's workflow filename `check.file` and name `check.name` in `.chrono-harness/release.json`. See [this repository's plan](.chrono-harness/release.json).

- `kind: copier` publishes a fixed Git commit. Each adopter chooses when and what to upgrade.
- `kind: binary` publishes one command for Linux x86_64 and macOS arm64. Provide `binary` and the host's executable `build` path. The workflow passes the platform and output directory. Build and verify the product there and write `<binary>-<platform>`. Consumers install by fixed version, URL and two digests.

A successful dev landing check publishes a preview identified by its run number. Dispatch Release on dev with the public preview tag in `preview`. The publisher verifies that preview, commit and repository checks, fast-forwards main and publishes stable from the same commit. Binary promotion reuses the verified preview bytes. Update the target version on dev when planning the next release.

With `release_plan.dependabot_pin: true`, stable binary publication uses repository permissions to write the public version, both platform URLs and SHA-256 values to `mise.toml` on the publisher's `component-actions/stable` branch. To recover a public release from a checkout with write access, supply the publisher repository, release commit and tag.

```sh
python3 .github/release/publish_pin.py --repository "$repository" --source-sha "$release_commit" --tag "$tag"
```

Binary projects using independent release workflows can pass `--binary` to verify the public tag and both assets before updating the recipe. Downstream projects call the composite Action with `uses: owner/repo@FULL_RECIPE_COMMIT`. It uses Python 3.11 or later to read the recipe, download the platform asset and verify SHA-256. Use the `executable` output or set `add-to-path: true` for later steps. The recipe has its own history without source release tags. Dependabot's github-actions ecosystem updates the fixed SHA. Revert an update commit to restore the previous version. To opt out, add the component's `dependency-name` such as `chrono-harness/chrono-harness-pr` to `ignore` in the downstream github-actions configuration. See [Example adoption](https://github.com/chrono-harness/chrono-harness-example/pull/673).

With `generate_check`, choose the installed commands actually invoked from PATH in `check_component_actions`. Choices depend on selected components with published installation Actions. CI installs those through pinned Actions and the rest via mise. Default Dependabot settings group each component separately. Retain those groups in custom updates. Local development continues to use setup.

For Copier source products, `version_policy: next_patch` increments the highest public stable patch for new commits. Raise the configured `version` for minor or major releases. The roadmap uses that target. Events for already released commits and their ancestors finish without publishing. The default `explicit` policy uses the repository version. Binary products retain native declarations.

Here, `check.pr_check_landings` enables Dependabot landing after ordinary Dependabot PR checks. It verifies auto-merge, the pinned head and the actual merge record before checking that commit. Release names the preview from the same PR check run number and rereads both workflow attempts, the PR and merge during promotion.

### Recover a missing dependency check

Run this in a Copier checkout. Supply the host repository and Dependabot PR number. Using the current gh login, the command looks up the original CodeQL run and applies deployed workflow checks to the PR, merger, both parents and run/attempt.

```sh
python3 .github/recover_landing.py chrono-harness/chrono-harness-judge-ci 88 --dispatch check-landed-dependency.yml
```

For Copier itself specify `copier.yml`. Omit `--dispatch` to inspect the source only. JSON `existing` lists recorded runs, links and states. `dispatched` gives the request receipt. Match it to the actual landing job and originals after completion. If the connection drops, check GitHub using the printed repository, workflow and CodeQL ID/attempt before any retry. Concurrent dispatchers can submit requests before GitHub records the first one.

## Template development

Branch from dev. Edit questions in `copier.yml`, translated copy in `locales/`, contribution forms under `.github/` and host files in `scaffold/`. Run `mise exec -- ./tests/check.sh` at the root to verify selections, customization, updates and publication.

The first offline render reads `.chrono-harness/published-rules.en.json` or `.chrono-harness/published-rules.json` from the downloaded template. When setup selects a newer Instructions release, run `mise run refresh-template-rules` to refresh both snapshots from `publish-rules`. Check the first guide with the template tests.

Self-checks pass rendered copies to comparison and update checks. Linked Git worktrees use `copier-renders/`. Managed worktrees register that directory for removal with expired worktrees, including copies left after interruption. Actions uses RUNNER_TEMP. Source archives and redirected renders use TMPDIR (default /tmp), managed by the temporary directory owner.

### Strict hosts and tag releases

Rust hosts with custom CI can set just `verus_macro_crate` in `strict_host_adapters`. Copier renders checks in `.chrono-harness/ci/host_adapters.rs`. Bind the deployed installer, selected mise configuration and roadmap workflow to that root. Schedule whole-root Verus and native Rust tests in the same affected operation. Native tests use `sha2 = "0.10"` for the deployed script digest and `toml` for the selected configuration. The proof compares the digest against the expected render for the answers. Regenerate after changing answers. Verify version resolution, downloads and installation through actual consumers.

With roadmap, strict adapters and Actions updates, set `roadmap_actions_lock: true` to use `gh actions-lock .github/workflows/issue-roadmap.yml`. Commit the workflow and `.github/workflows/actions.lock` and supply `serde_yaml` in the adapter test project. Verification reads checkout references from the lock and validates GitHub.com repository identity. Both installation steps must pin the same Host Release commit. Remaining workflow bytes must match the selected template. Actions checks reachability at runtime. Without this option strict hosts compare the entire workflow byte for byte.

Rust tools with a shell mise installer, a source → build → publish tag workflow and strict FILEMAP can supply `binary`, the ordered `ci_tools` actually installed and the existing Verus macro export crate `verus_macro_crate`. The default full installation also uses this proof root for the deployed installer.

Register the installer, release workflow and generated root as programs with the same affected whole-crate Verus operation and dedicated Cargo behavior check. Target the same file directly. The test dependencies are `toml = "0.9"` with parse, serde and std, `serde_yaml = "0.9"`, `tree-sitter = "0.25"` and `tree-sitter-bash = "0.25"`. They read the actual workflows, installer and publication commands. Verus checks manager selection, ordering and prerequisite job conditions. Downstream execution verifies real POSIX and GitHub behavior. Bindings pin the manager table, platform digests, tools, publisher and tag arguments. The fixed upstream interfaces are host-bootstrap v0.1.0-alpha.15 `ci-install-table-v1 manager` and host-release v0.1.0-alpha.21 `check-pushed-tag`.

Register generated mise TOML as a program under the same root. Setup checks tool selection and the order of installation and instruction refresh. Host installation verifies release tags and digests. For organization tools also connect the adjacent selected-chrono-harness.toml to that root and native tests. A single platform table generates asset suffixes and digest positions. Verus checks the two platforms' mapping. Native checks inspect the actual TOML URL and checksum expressions. Real installation exercises mise evaluation and downloads.

Bind the deployed roadmap workflow as a program to that root and native tests. The test project's `sha2 = "0.10"` checks the workflow against the selected template. The workflow calls installed `chrono-host-release sync-release-issue` and `sync-roadmap` directly. Host Release owns GitHub I/O, recovery, milestone decisions, Rust tests and proofs.

Ordinary long-lived primary checkouts use host-bootstrap to allocate private directories under `target/native-checks/`. Success releases them immediately. A failure or forced interruption keeps material for diagnosis and transfer. Copy needed evidence to independent storage within the window. `mise run harness-maintain-checks` reclaims directories over 24 hours old after consumers exit. Check actual deletion after running maintenance.

Update behavior, acceptance and prerequisites in the implementation PR. At the organization entry, run `mise exec -- chrono-spec list copier` to browse clauses. See the [catalog](spec/catalog.json) and [SPEC protocol](https://github.com/chrono-harness/chrono-harness-main/blob/dev/spec/graph.md).
