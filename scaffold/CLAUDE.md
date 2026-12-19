{% if language == 'en' -%}
# {{ repository ~ ' project guide' if repository and not portable_guides else 'Project guide' }}

See the [Chrono Harness project index](https://github.com/chrono-harness/chrono-harness-main) for component documentation, repositories and examples.

See the [usage guide](.chrono-harness/USAGE.md) ([简体中文](.chrono-harness/USAGE.zh-CN.md)) for branches, installation and tool commands.
{% else -%}
# {{ repository ~ ' 工作说明' if repository and not portable_guides else '本仓工作说明' }}

组件的用途、开发仓库和示例见 [Chrono Harness 用户与开发者入口](https://github.com/chrono-harness/chrono-harness-main)。

本仓分支、安装命令和工具入口见 [USAGE.md](.chrono-harness/USAGE.md)（[English](.chrono-harness/USAGE.en.md)）。
{% endif %}

{% if rust_contracts %}{% if language == 'en' %}Write a Verus postcondition on each production Rust decision and register its strict proof in the owning test plan. [Rust contract checks](.chrono-harness/USAGE.md#rust-contracts)
{% else %}在实际执行判断的 Rust 生产函数上写 Verus 后置条件，在所属测试计划登记严格证明。[Rust 生产函数契约](.chrono-harness/USAGE.md#rust-contracts)
{% endif %}

{% endif %}{% if project_guide %}
{{ project_guide }}

{% endif %}
{% if generate_check %}
{% if language == 'en' %}After making changes, run `mise run harness-check`. It runs `{{ check_command }}` locally and on `{{ check_os }}` in GitHub Actions.
{% else %}修改后执行 `mise run harness-check`。本仓登记的实际命令为 `{{ check_command }}`。GitHub Actions 在 `{{ check_os }}` 运行同一入口。{% endif %}
{% elif not project_guide %}
{% if language == 'en' %}Document this project's purpose, source directories and local check command outside the generated block.
{% else %}本仓使用自己的源码和业务检查。接入已有项目时，在本文件的生成块外写明项目职责、源码位置和本地验证命令。{% endif %}
{% endif %}
{% if 'instructions' in features %}
{% if language == 'en' %}## Shared instructions

Select rules in `.chrono-harness/rules.json` and add project instructions outside the generated block. See the [attribution](docs/licenses/methodology-attribution.md) and [Apache license](docs/licenses/trureturing-Apache-2.0.txt).
{% else %}## 基础指令

规则选择在 `.chrono-harness/rules.json`。可在下方生成块外追加本仓说明。规则来源和许可见 [来源说明](docs/licenses/methodology-attribution.zh-CN.md) 和 [Apache-2.0](docs/licenses/trureturing-Apache-2.0.txt)。

{% endif %}
{% set feed = (published_english_feed if language == 'en' else published_instruction_feeds) | first -%}
<!-- chrono-instructions:begin -->
{{ feed.notice }}
{% for rule in feed.rules %}
## {{ rule.id }}

{{ rule.text }}
{% endfor -%}
<!-- chrono-instructions:end -->
{% endif %}

{% if language == 'en' %}## Project instructions

<!-- Add project-specific instructions here. -->
{% else %}## 本仓追加指令

<!-- 在本节追加仓库自己的指令。 -->
{% endif %}
