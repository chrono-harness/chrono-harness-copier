# Chrono Harness for Copier

[简体中文](README.zh-CN.md)

Add Chrono Harness to an existing Git project with Copier. For a new repository, use the [GitHub template](https://github.com/chrono-harness/chrono-harness-template/generate). The [component index](https://github.com/chrono-harness/chrono-harness-main) describes the tools.

## Add the template

Install Git, uv and mise. From your project root, run:

```sh
uvx --from copier==9.19.1 copier copy gh:chrono-harness/chrono-harness-copier .
mise trust
mise run harness-setup
```

Choose **English** (the default) or **简体中文**. For a scripted install, pass `-d language=zh-CN` to `copier copy`. Press Space to deselect tools and Enter to accept. If you select `pr`, enter the GitHub repository as `owner/name`. You can supply project-specific guidance in its original language. Open `AGENTS.md` or `CLAUDE.md` for the resulting instructions and `.chrono-harness/USAGE.md` for the selected commands.

Copier saves the template version and language in `.chrono-harness/template-answers.yml`. Commit the answers and generated files together. To change languages without changing template versions, run this in a clean checkout:

```sh
uvx --from copier==9.19.1 copier update --defaults --vcs-ref :current: --answers-file .chrono-harness/template-answers.yml -d language=zh-CN
mise run harness-setup
```

Use `language=en` to switch back. To adopt a newer template, replace `:current:` with its release tag. Updates reuse the saved language. On the first upgrade from a version that predates the language question, choose `zh-CN` to keep Chinese. Review the diff before committing. If host edits overlap changes inside the generated rule block, run setup to rebuild the block from your rule selection and resolve any edits outside it.

## Tools and checks

Setup and CI use `curl` and `shasum` to fetch and verify pinned platform assets in private temporary files. The generated repository contains no compiled tools. By default, setup uses the versions, platform URLs and SHA-256 digests in the pinned mise recipe. Use `tool_install_channels` for the project default and `tool_versions` for individual commands. For example, with a default of `preview`, `{"chrono-pr":"stable","chrono-diagnostics":"v0.1.0"}` tracks the latest stable PR tool and pins diagnostics. For a single install, run `CHRONO_TOOL_CHANNEL=preview mise run harness-setup`. CI installs through `sh .chrono-harness/install-tools.sh`. Rust and Verus use paired toolchains. Check the installed versions with `mise current`.

Select all tools for the registered `chrono-harness check` workflow, or use `generate_check` and `check_command` to call the project's own check. With `instructions` enabled, setup refreshes the root guide from the published rules for the project language. Select rules by ID using `all` with optional `exclude`, `only` with `include`, or `off` in `.chrono-harness/rules.json`. Keep project-specific instructions outside the generated block.

### When a tool needs a minimum version

The generated v4 configuration records each tool's version query. Keep the installation pin and SHA-256 in the recipe. Leave version constraints out of the tool declaration unless a specific operation needs a feature.

For example, if a registered Python operation named `read_manifest` imports `tomllib`, add `"version_requirements": [{"consumer":"read_manifest","feature":"tomllib","minimum":"3.11.0"}]` to that Python tool in each applicable platform configuration. Remove any `expected_version` string from that declaration.

If a plan includes `read_manifest` and Python is below 3.11.0, the check rejects that plan before running its operations. A plan using the same interpreter without `read_manifest` does not inherit this minimum. The check report in `.chrono-harness/state/` retains the observed executable, digest and version output. A failed probe or command still fails the check.

## GitHub collaboration

The template can generate four issue forms and a PR template. Set `github_templates=false` to keep your existing forms. With `manage_roadmap` enabled, issues and milestones follow the project's release plan. Set `publisher_workflow` to the release workflow name so its completion updates the roadmap.

Set `dependabot_updates` to a native v2 updates list with the ecosystem, directories and schedule. An empty list disables scheduled updates. Set `dependabot_auto_merge=false` to merge updates manually. Configure required checks and **Allow auto-merge** in GitHub for automatic merging.

With automatic merging enabled, set `dependabot_compatible_only=true` to restrict requests to single, verified Dependabot commits updating one direct, stable npm or Cargo dependency within its major version (1 or later). The default is false and keeps the existing policy for all eligible bot PRs. A read-only job uses pinned Dependabot metadata and checks the exact commit, versions and manifest or lockfile paths. Groups, 0.x, prereleases, Actions, maintainer changes and insufficient evidence leave the PR for an agent. Inspect failed metadata requests before retrying. Only the job requesting GitHub auto-merge for the event head needs contents and pull request write access. Neither job checks out the PR. Keep the target branch's required checks enabled. Review pending auto-merge requests when changing policies because the new workflow only governs new requests.

## Template development

A release-enabled project publishes a preview after its registered development check succeeds. To promote it, dispatch Release on `dev` with the public preview tag in `preview`. The publisher verifies its own preview and source commit. Each consuming project chooses when to upgrade.

Develop on `dev`. Edit the questions in `copier.yml`, localized text in `locales/` and rendered files in `scaffold/`. Run `mise exec -- ./tests/check.sh` to check rendering, updates, tool selection, roadmap behavior and release logic. See the [implementation guide](docs/template-implementation.md) and [product requirements](spec/catalog.json).

The [Chinese reference](README.zh-CN.md) includes detailed instructions for migrating older template sources, configuring strict hosts, retaining reports and publishing independently versioned components.
