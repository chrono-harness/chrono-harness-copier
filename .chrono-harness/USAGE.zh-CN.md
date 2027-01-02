# chrono-harness-copier 使用说明

[English](USAGE.md) · [模板接入](../README.zh-CN.md) · [中文规范](../spec/catalog.zh-CN.json)

组件的用途、开发仓库和示例见 [Chrono Harness 用户与开发者入口](https://github.com/chrono-harness/chrono-harness-main)。

本仓维护供独立仓库选装工具的 Copier 模板。

开发分支为 `dev`，正式分支为 `main`。已选组件见 [Copier 答案](template-answers.yml)。

[组织协作规范](https://github.com/chrono-harness/chrono-harness-instructions/blob/dev/docs/contributing.md)

## 安装或恢复工具

首次检出运行 `mise trust` 和 `mise run harness-setup`。本仓的[安装请求](installer/request.json)为每个 Chrono 工具选择 `stable`，每次安装时解析最新公开正式版并核对下载摘要。选择 `pinned` 时读取固定配方 [.config/mise/conf.d/chrono-harness.toml](../.config/mise/conf.d/chrono-harness.toml)。模板答案 `tool_versions` 可以为每个工具选择 stable、preview 或精确标签。临时运行 `CHRONO_TOOL_CHANNEL=preview mise run harness-setup` 会为已选组织工具安装各自最新测试版，也可以把 `preview` 换成 `stable` 或精确的 `v` 标签。再次运行普通安装即可恢复本仓选择。本仓的 Install base tools 工作流在 Ubuntu 和 macOS 上通过同一入口安装。各分支、标签和 detached HEAD 使用相同规则。

本仓的 [mise 选版文件](../.config/mise/conf.d/selected-chrono-harness.toml) 由完整模板渲染生成。只有固定配方和安装请求都与回执匹配时，才采用 `.chrono-harness/state/tool-selection/versions.toml` 中的版本。任一输入变化后请重新运行安装。升级时，安装器成功发布回执后会移除旧的 `zz-chrono-harness-resolved.toml` 覆盖文件。安装失败时请保留原始错误和此前的选版，排除原因后再试。

刷新根指南使用 `mise run harness-setup`。本仓选择在 [.chrono-harness/rules.json](rules.json)。模板答案和 mise 语言均为 `en`。[同版中文规则](https://github.com/chrono-harness/chrono-harness-instructions/blob/10b40e850e5d03cd2de01e202207dc07edcaee6a/rules.json)。根指南的生成块之外可以写本仓说明。

需要查询指定 PR 时，运行 `mise exec -- chrono-pr pr-status --pr NUMBER --head-sha SHA`。有相关本地提醒时，PR 命令会在标准错误流中附上一行提示。

## 本地维护

在主检出运行 `mise run harness-setup` 会安装固定的 [Worktree](maintenance-worker.toml)，每两小时按[本仓策略](cleanup.json)维护。受管工作树连续空闲六小时且保全成功后才可回收。原分支不删除，恢复分支以 `retained/` 开头。原有原生检查目录保留 86400 秒。

CI 和关联检出跳过安装。本次跳过用 `CHRONO_WORKTREE_TIMER=off mise run harness-setup`。卸载已有服务时在主检出运行 `mise exec -- chrono-worktree host-maintenance-uninstall --host-root . --label-prefix chrono.worktree`，后续安装继续设置跳过变量。

### 早期 Copier 测试缓存

[Worktree 登记](worktree.json)指定 Cargo 目标，使用主检出的[维护脚本](maintain-linked.sh)处理已经交接的关联检出。Worktree 0.5.0 及以上版本核对程序并持有两份租约。启用前先升级安装端和定时工作器。回退时先移除该登记并刷新绑定此文件的集中范围，再降级。

早期构建在 `.chrono-harness/state/copier-tests/debug/incremental` 下留下编译缓存。整棵增量目录一天没有变化后，脚本核对 Cargo 标记与锁文件、Git 归属、设备、目录身份及使用者。仅移除单链接的 rustc 对象文件、链接时优化前的位码和缓存表。遇到链接、嵌套仓库、已跟踪文件、读者或近期变化就保留。锁、构建脚本、程序、诊断、共享元数据和报告仍可读取。当前构建把中间文件放在 `.chrono-harness/state/preparation/copier-cargo`。

定时回执的 `linked_scratch_maintenance` 和原始进程输出可核对结果。执行成功时也可能没有文件符合条件。无法核实读者或删除不完整时须检查原始错误。需要时可由 Cargo 重新构建符合条件的缓存。

## 本仓验证

模板选项在 `copier.yml`，生成宿主的文件在 `scaffold/`，模板自身的检查在 `tests/`。从仓库根目录运行 `./tests/check.sh` 验证生成结果、路线图和发布流程。

逐文件依赖、检查和成本见 [FILEMAP.json](FILEMAP.json)。安装选择、渲染及发布的输入与责任见[模板实现说明](../docs/template-implementation.zh-CN.md)。

提交候选后运行 `mise run harness-check`，按 [projects.json](projects.json) 和文件登记选择受影响的操作。首次失败时核对实际候选、第一条错误和 `.chrono-harness/state/` 下的检查原件。安装校验失败时核对平台、下载地址和摘要，修正来源后重新运行安装。不要跳过校验或提交生成的二进制。

[依赖落地恢复](../README.zh-CN.md#从已合并的依赖-pr-恢复落地检查) · [发布预览及晋升](../README.zh-CN.md#自动发布)
