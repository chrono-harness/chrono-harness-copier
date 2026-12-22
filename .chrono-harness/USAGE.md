# Working on chrono-harness-copier

[简体中文](USAGE.zh-CN.md) · [Adopt the template](../README.md) · [Requirements](../spec/catalog.json)

This repository maintains the Copier template for projects choosing Chrono Harness tools. See the [component index](https://github.com/chrono-harness/chrono-harness-main) for owners and examples. Develop against `dev` and promote stable releases to `main`. See [saved answers](template-answers.yml) for selected tools and the [contribution guide](https://github.com/chrono-harness/chrono-harness-instructions/blob/dev/docs/contributing.md) for collaboration.

## Install or restore tools

Run `mise trust` and `mise run harness-setup` on first checkout. This repository’s [installation request](installer/request.json) selects `stable` for each Chrono tool. Setup resolves the latest public stable releases and verifies the downloads. The [mise recipe](../.config/mise/conf.d/chrono-harness.toml) supplies the fixed versions for `pinned`. The answer `tool_versions` can select stable, preview or a specific tag per tool. Use `CHRONO_TOOL_CHANNEL=preview mise run harness-setup` for one installation of the latest previews. Substitute `stable` or an exact `v` tag as needed. Run ordinary setup again to restore the saved choices. Install base tools uses this entry on Ubuntu and macOS. The same rules apply on branches, tags and detached commits.

The [mise selection file](../.config/mise/conf.d/selected-chrono-harness.toml) comes from the full Copier render. It reads `.chrono-harness/state/tool-selection/versions.toml` only when the receipt matches both the recipe and the installation request. Run setup after either input changes. On upgrade, successful publication retires the old `zz-chrono-harness-resolved.toml` override. If setup fails, preserve the error and previous selection and fix the cause before retrying.

Setup refreshes the root guide using [rules.json](rules.json). This host selects `en` in the answers and mise configuration. See the [matching Chinese rules](https://github.com/chrono-harness/chrono-harness-instructions/blob/8ca5c8c09a47aeececce1a963678d4263520e0eb/rules.json). Write local instructions outside the generated block.

To inspect a specific PR, run `mise exec -- chrono-pr pr-status --pr NUMBER --head-sha SHA`. PR commands print any relevant local reminder on stderr.

<a id="本地维护"></a>
## Local maintenance

Setup in a primary checkout installs the pinned [Worktree worker](maintenance-worker.toml). Every two hours it applies [the host policy](cleanup.json). A managed worktree needs six idle hours and successful preservation before removal. The original branch remains and recovery branches start with `retained/`. Native check directories retain their 86,400-second window.

CI and linked worktrees skip installation. To skip once, run `CHRONO_WORKTREE_TIMER=off mise run harness-setup`. To uninstall an existing service, run `mise exec -- chrono-worktree host-maintenance-uninstall --host-root . --label-prefix chrono.worktree` from the primary checkout. Keep setting the opt-out for future installations.

<a id="本仓验证"></a>
## Verify the template

Edit [questions](../copier.yml), [rendered host sources](../scaffold/) and [checks](../tests/). Run `./tests/check.sh` at the repository root to verify rendering, the roadmap and release behavior. See [FILEMAP.json](FILEMAP.json) for dependencies and cost and the [implementation guide](../docs/template-implementation.md) for installation, rendering and release responsibilities.

After committing a candidate, run `mise run harness-check`. The [project registry](projects.json) and file registrations select affected operations. For a failure, check the candidate, the first diagnostic and the original output under `.chrono-harness/state/`. For a download verification failure, check the platform, URL and digest. Fix the source and rerun setup. Keep verification enabled and compiled tools out of Git.

[Recover a missing landing check](../README.md#recover-a-missing-dependency-check) · [Publish and promote a preview](../README.md#automatic-releases)
