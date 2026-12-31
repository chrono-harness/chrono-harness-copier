# chrono-harness-copier

[English](README.md) · [贡献者指南](.chrono-harness/USAGE.zh-CN.md) · [实现与验证](docs/template-implementation.zh-CN.md) · [中文规范](spec/catalog.zh-CN.json)

本仓开发 Chrono Harness 的 Copier 源模板。已有仓库可以按需安装组件并在后续升级时保留本地配置。新建 GitHub 仓库可用 [chrono-harness-template 的 Use this template](https://github.com/chrono-harness/chrono-harness-template/generate)。

组件的用途、开发仓库和示例见 [Chrono Harness 用户与开发者入口](https://github.com/chrono-harness/chrono-harness-main)。

[接入](#接入模板) · [更新](#更新选项或模板) · [选装工具](#工具与检查) · [GitHub 协作](#github-协作) · [发行](#自动发布) · [排错](#从已合并的依赖-pr-恢复落地检查)

## 接入模板

先安装 Git、uv 和 mise。支持 Linux x86_64 和 macOS arm64。在项目根目录运行下面的命令。按空格取消选择、回车确认。选择 `pr` 时填写 GitHub 仓库名 `owner/name`。

```sh
uvx --from copier==9.19.1 copier copy gh:chrono-harness/chrono-harness-copier .
mise trust
mise run harness-setup
```

首次安装选择最新的正式版本。用 `--vcs-ref <tag>` 可以选择指定正式版或预览版。Copier 将选中的标签和本仓答案写入 `.chrono-harness/template-answers.yml`。

首次接入默认英文。选“简体中文”或在 copy 命令加 `-d language=zh-CN` 可生成中文。已有项目升级到支持语言选择的版本时可显式指定语言；以后更新会沿用答案。切换时运行 `uvx --from copier==9.19.1 copier update --defaults --vcs-ref :current: --answers-file .chrono-harness/template-answers.yml -d language=en`。

打开 `AGENTS.md` 和 `.chrono-harness/USAGE.md`，检查安装结果并运行 `mise current`。一起提交答案和生成文件。英文项目把中文使用说明、PR 模板和四份 Issue 表单放在同名的 `*.zh-CN.*` 文件，中文项目用 `*.en.*` 提供英文版。GitHub 默认使用无语言后缀的 PR 模板。另一份模板在 `.github/` 下，可在写 PR 时参考。

## 更新选项或模板

先提交工作树里的本地改动。要调整本仓安装的工具，运行下面的命令重新选择，然后运行 `mise run harness-setup`。取消选项后，本仓的安装清单会移除对应工具。共享缓存仍可能供其他仓库使用。

```sh
uvx --from copier==9.19.1 copier update --vcs-ref :current: --answers-file .chrono-harness/template-answers.yml
```

从 alpha.5 迁移时，先核对旧生成块、catalog、manifest 和 host-context 中的本地修改。将选择迁入 `.chrono-harness/rules.json`，把本仓追加说明放回 `CLAUDE.md`。确认继承结果后删除旧生成块和已经迁移的输入。

升级模板本身时，将 `:current:` 换为目标发行标签。Copier 将模板变更与本仓已提交的定制合并，重叠修改由本仓处理。审核生成的 diff 后提交。

全部工具和业务检查都取消时，可以跳过 mise 步骤。选择记录位于 `.chrono-harness/template-answers.yml`，规则取舍归宿主的 `.chrono-harness/rules.json`。

旧宿主按 ID 裁剪过规则时，Copier 的三方合并可能在 `CLAUDE.md` 中标出冲突。若冲突都在 `chrono-instructions:begin` 和 `chrono-instructions:end` 之间，运行 `mise run harness-setup` 会按宿主的 `rules.json` 重建该块。核对块外的本仓说明后，用 `git add -- CLAUDE.md` 记录解决结果。块外的冲突按宿主实际修改合并。

## 工具与检查

在已有仓库的根目录运行 Copier。默认勾选全部可安装组件和 Verus。`test-git` 提供两个测试命令 `chrono-test-git` 和 `chrono-test-git-profile`。用空格取消任意工具，也可以全部取消。工具从各自选定的发行下载，mise 按 SHA-256 校验，安装在工作树外。选中 Verus 会一并安装其依赖的 Rust 1.100.1。

单选 cache 会安装 runner，恢复缓存、运行命令探测和保管原件时使用。默认选中 diagnostics，也可单选用来回收宿主滚动日志。只选 worktree 的宿主若启用 `.chrono-harness/logging.json`，须同时选择 diagnostics；未启用日志的宿主可取消。

单选 worktree 可创建、维护和清理工作树。使用需要读取项目登记的检查流程时可加选 registration。选中 host-bootstrap 或 host-release 会一并安装其使用的 chrono-judge-registration。选装 host-release 还会安装校验原始构建报告的 host-bootstrap。

单选 host-bootstrap 或 host-release 也会安装 runner，用于校验编译器输出、进程回执和保管已登记的产物。

单选 judge-mixed 会安装 runner 和 registration。runner 校验原生判官请求，registration 提供固定提交的登记与语义文件。mixed 的分类和文档路径查询可以单独运行。

单选 judge-filemap 会安装 runner、registration 和 mixed。FILEMAP 用 runner 读取固定 Git 端点、执行受限操作，用 registration 和 mixed 解释提交登记和变更内容，选择受影响的测试。

单选 inputs 会安装 runner 读取固定 Git 事实、执行受限命令并交接保管原件，也安装 registration 解释 capture 和有执行单元的 compose。启用滚动日志时同时勾选 diagnostics。带执行单元的 compose 还使用 routes、FILEMAP 和 mixed。pair 和无执行单元的 compose 可离线单独运行。

单选 registration 会安装 runner 和 routes。完整登记检查用 runner 读取固定提交、记录进程回执，用 routes 校验执行单元分配。

新项目默认选择 [skills](https://github.com/chrono-harness/chrono-harness-skills) 并开启 Rust 契约。它从可信的 Rust 策略和 Markdown 模板生成并核对 SKILL.md。单选 skills 也会安装 registration、runner、routes、Rust 和 Verus。更新沿用原选择。已有项目若保存了关闭契约的答案，选中 skills 时需要同时传入 `-d rust_contracts=true`。只取消 skills 会保留原生检查和维护。使用自定义检查的项目在自己的计划里登记相应操作。

单选 judge-projects 会安装 runner、FILEMAP、routes 和 registration，用于执行登记操作、读取受影响节点、校验计划和原始执行回执，以及解释退役测试。

单选 judge-workflow 会安装 runner、projects、routes 和 registration。runner 核验封存请求和进程记录，其余工具读取项目结果、核对计划与回执、解释固定提交的登记。

单选 judge-ci 会为 FILEMAP 的端点查询安装 runner，也安装 FILEMAP 和 projects，用于按变更选择测试、核对项目配对，以及执行选中的计划并收集原始进程回执。完整调度和收集使用随装的 routes、mixed 与 registration。

单选 routes 会安装 runner、FILEMAP 和 registration，用于核验原生请求、读取固定源码、解读影响范围和退役测试。

单选 judge-cost 会安装 runner、FILEMAP 和 registration，分别用于校验请求、读取变更成本所需的输入和解释登记。只生成工作流的仓库可以单选 ci。需要按变更调度执行单元或汇总其报告时，同时选择 ci 和 judge-ci。支持 Linux x86_64 和 macOS arm64。

### 选择版本并恢复安装

每个仓库可以独立选择各工具的发行版本。用本版模板新建项目时，默认采用 `tool_install_channels: stable`，每次安装时解析各个已选 Chrono 工具的最新公开正式版。更新模板时沿用已保存的选择。选择 `pinned` 可读取宿主的 `.config/mise/conf.d/chrono-harness.toml` 固定配方，也可以选择 `preview`（最新公开测试版）或精确的 `v` 标签。按命令设置 `tool_versions`，同一仓库可以混用通道和精确标签。例如仓库选 `preview`，在 `tool_versions` 中填写 `{"chrono-pr":"stable","chrono-diagnostics":"v0.1.0"}`，其余工具继续跟随最新测试版。Rust 和 Verus 使用配对的固定工具链。工具选版不改变 Copier 模板版本或 CI 固定的 Action 引用。

临时试用测试版可运行 `CHRONO_TOOL_CHANNEL=preview mise run harness-setup`。该环境变量也接受 `stable` 或精确标签，如 `v0.1.0-alpha.3`，覆盖本次安装的所有已选组织工具。移除变量后再次运行安装，先采用每个工具的 `tool_versions`，其余工具采用 `tool_install_channels`。本地分支、标签和 detached HEAD 都遵循相同顺序。选择同一个精确标签时，每个启用的组织工具都须公开该标签及两平台资产。

已有项目从旧的 `dev` 或 `all` 选项升级时，运行 Copier 更新并以 `-d tool_install_channels=preview` 或 `-d tool_install_channels=stable` 选择本仓默认值。原来按 integration 分支保存的标签可直接放入 `tool_versions`，以后在任意分支都生效。

CI 使用 `sh .chrono-harness/install-tools.sh` 进行同样的安装。固定配方直接使用宿主登记的 URL 和 SHA-256。动态选择时，安装器读取 GitHub Releases，核对两平台资产和本机实际 SHA-256，通过后一次发布本检出的版本和校验值文件 `.chrono-harness/state/tool-selection/versions.toml`。受跟踪的 mise 配方根据版本从已登记的仓库下载。该目录只接受这一普通文件，供 `mise which` 和 `mise exec` 使用。缺少或截断 GitHub 的最终响应头时，安装器停止分页并返回错误。遇到缺失发行、网络、清单发布或校验错误，安装失败并保留上次成功结果。升级已有动态覆盖的宿主时，mise 继续使用旧覆盖，直至新安装成功。全部回到固定配方并安装成功时，安装器撤下此前的动态覆盖。

### 选择共享规则

安装时可填写本仓职责、源码位置和验证命令，模板会将它们直接写入根指南。每个仓库的 `AGENTS.md` 链接到本仓的 `CLAUDE.md`。默认生成的根文件包含首次安装、PR 与验证入口，以及 chrono-harness-instructions 发布的默认规则全文。克隆仓库即可阅读。工具的版本和校验值在本仓的 mise 清单中。

模板安装的 `.chrono-harness/rules.json` 默认为 `{"mode":"all"}`，省略该文件同样接受全部当前和以后新增的规则。选装 instructions 的仓库用 `mise run harness-setup` 从上游刷新本仓选择的规则。仓库自己的职责、源码位置和检查入口放在生成块之外。同步失败会保留原指南。

| 需求 | 配置 |
| --- | --- |
| 全部接纳 | 省略文件或 `{"mode":"all"}` |
| 屏蔽个别 ID | `{"mode":"all","exclude":["job.wait"]}` |
| 仅接纳部分 ID | `{"mode":"only","include":["artifact.cleanup","job.wait"]}` |
| 关闭基础规则 | `{"mode":"off"}` |

查阅[上游规则及稳定 ID](https://raw.githubusercontent.com/chrono-harness/chrono-harness-instructions/published-rules/rules.json)。本地说明可写在 `CLAUDE.md` 末尾的“本仓追加指令”一节。重新选择工具时，Copier 会保留这些说明。启用继承需要网络和 curl；读取失败时命令报告失败。关闭继承可以离线工作。

### 管理检查原件

本地 scoped 检查会登记供单元报告和汇总读取的原件。采用 runner 维护的宿主可选 `local_check_retention: true`，使用 `mise run harness-setup` 安装 runner 并初始化缺失的 24 小时策略，维护入口为 `mise run harness-maintain-checks`。将初始化的策略提交到宿主仓库。初始化步骤从模板固定的 runner 读取默认策略。宿主选定的 runner 版本继续负责日常检查和维护。已有 `.chrono-harness/retention.json` 的宿主保留自己的窗口和生产者。使用 worktree 或其他专属维护入口的宿主继续使用原入口。生成的 `.chrono-harness/USAGE.md` 说明一次维护的入口、报告引用、窗口内转存和实际回收时机。只下载工具或只输出 stdout 的检查可以关闭这个选项。

若本仓的原生检查使用 `chrono-host-bootstrap native-scratch run`，在模板答案里设置 `native_check_keep_seconds: 86400`，将该编译目录的时限设为一天。模板会安装负责目录的工具，通过同一个 `mise run harness-maintain-checks` 入口回收已到期且租约已释放的目录。只需原生目录维护的宿主也可单独启用。默认值 0 表示关闭。

要在保留窗口结束后释放最后一次成功的本地完整检查报告，在 `expire_local_check_slots` 数组中填写本仓检查登记中的固定报告路径，例如 `[".chrono-harness/state/collection/check.json"]`。默认数组为空。每条路径只填一次。CI 上传、发布交接和失败诊断所需的报告由相应消费者管理。

默认完整安装会生成 `.chrono-harness/FILEMAP.json` 与宿主检查。安装后提交首次同步的指南。新增业务文件时，在 FILEMAP 声明文件与测试的依赖，并在 `.chrono-harness/projects.json` 登记实际操作。使用自有业务检查时，填写已有的检查命令和运行平台。本地与 GitHub Actions 都会执行 `mise run harness-check`。已有登记式检查的项目可以沿用自己的工作流。

### 为登记操作分配独立临时目录

以下载比对为例，在宿主提交脚本、文件登记和 `.chrono-harness/projects.json` 中的操作。在现有脚本的 `actions` 中可加入 `"download":{"operation":"audit.download","tool":"sh","argv":["tools/check-download.sh"]}`。宿主负责脚本、输入和持久结果。Worktree 要求在已提交的项目和脚本中恰好匹配一项，且工具已登记。

启用全部工具、模板登记检查和维护，在新装或更新时传入 `-d 'worktree_operations=["audit.download"]'`。核对实际安装及维护程序固定版本均为 Worktree v0.2.2 或更高版本，覆盖安装渠道后也要核对。合并定制、提交并在可信主检出重新安装。自管检查命令的宿主保留默认值 `[]`。如生产者或路径有冲突，先解决再使用，禁止接管已有内容的目录。

```sh
env -i PATH="$PWD/.chrono-harness/bin:/usr/bin:/bin" .chrono-harness/bin/chrono-worktree use --operation audit.download
```

在可信主检出执行，仅传入本地工具搜索路径。脚本、工具和配置须可信，操作及配置的环境值不得包含凭据或机器身份。写入前要求 `CHRONO_ARTIFACT_DIRECTORY` 非空且与 `TMPDIR` 一致。在该目录下载和解包，等待所有读者退出，将运行 ID、原件摘要和判断另存后返回。独立读者仅打开路径不会取得租约。常规检查和直接调用脚本不会申请此目录。

分别核对进程退出和 `artifact_directory.handoff`。每次分配 `.chrono-harness/state/operation-runs/` 下的全新目录。原两小时维护按**整个分配目录**处理，要求连续空闲六小时，且成功结束至少六小时，失败后或中断分配创建后至少 24 小时。活跃租约、待交接引用和归属不明时保留。沿 `producer_drains` 核对维护原件。关闭或降级前先停用入口，转存所需原件，等维护处理完目录和元数据，再以 `-d 'worktree_operations=[]'` 更新。撤销登记不会回收旧数据。

## 工具需要最低版本时

默认生成的 v4 配置保留每个工具的版本查询。安装配方继续指定发行版本和 SHA-256。只有操作依赖版本特有功能时，才在工具声明中填写版本要求。

例如，已登记的 Python 操作 `read_manifest` 需要导入 `tomllib`，可在适用平台配置的 Python 工具上添加 `"version_requirements": [{"consumer":"read_manifest","feature":"tomllib","minimum":"3.11.0"}]`，同时去掉该工具的 `expected_version` 字符串。

如果执行计划包含 `read_manifest`，且 Python 低于 3.11.0，检查会在执行各项操作前拒绝这份计划。使用同一解释器但未选中 `read_manifest` 的计划不受这个下限约束。在 `.chrono-harness/state/` 的检查报告里可以核对实际执行文件、摘要及版本输出。查询或命令执行失败时仍会报错。

## 迁移已有宿主的 Copier 来源

原 `chrono-harness-template` 的 Copier 宿主保留自己的选择和追加说明。迁移前提交已修改的文件，从 `.chrono-harness/template-answers.yml` 读取当前 `_commit` 标签，在新旧源上核对同一标签的 Git 文件树。以下命令在宿主内执行，将第一行的标签改成本仓当前记录的值。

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

树相同后，把 answers 的 `_src_path` 改成 `gh:chrono-harness/chrono-harness-copier`，保留 `_commit` 及其他回答，提交这行变更。先用当前标签验证，再按需升级目标版本。

```sh
uvx --from copier==9.19.1 copier update --defaults --vcs-ref "$tag" --answers-file .chrono-harness/template-answers.yml
```

核对生成的 diff 和本仓的业务检查。临时的 `$audit` 在比较完毕后可以删除。本仓开发者从 `dev` 开分支，修改 `scaffold/` 或 `copier.yml`，在仓库根运行 `mise exec -- ./tests/check.sh` 验证默认选装、宿主定制和发布配方。

## GitHub 协作

仓库默认安装 GitHub 的四类 Issue 表单和 PR 模板。已有协作模板的仓库可在 Copier 中关闭 `github_templates`。

新生成的仓库默认在工作日检查 GitHub Actions。设置 `dependabot_updates` 可调整扫描范围。空列表关闭；每项沿用原生 v2 字段，如 `package-ecosystem`、`directory` 或 `directories`、`schedule` 和 `groups`。未指定 `target-branch` 的项目使用 `dev_branch`。新仓若只使用 GitHub 默认分支，可以将 `dev_branch` 留空，更新和自动合并都会跟随该仓当前的默认分支。例如：

```yaml
dependabot_updates:
  - package-ecosystem: github-actions
    directory: /
    schedule: {interval: weekly}
  - package-ecosystem: cargo
    directories: [/crates/app, /crates/app-tests]
    schedule: {interval: weekly}
```

需要在周末发布的宿主可以为相应生态设置 `schedule: {interval: cron, cronjob: "17 22 * * *"}`。这个例子把原生 Dependabot 检查安排在每天 22:17 UTC。GitHub 的 `daily` 计划只覆盖周一至周五。维护者可以在 Dependency graph 的 Dependabot 更新记录里核对实际扫描时间、依赖版本和生成的 PR。[GitHub 计划字段](https://docs.github.com/en/code-security/reference/supply-chain-security/dependabot-options-reference#schedule)

选装后默认启用 `dependabot_auto_merge`。在 GitHub 仓库设置打开 **Allow auto-merge**，并为开发分支登记实际 PR 检查为必需状态检查。GitHub 在这些要求满足后合并同仓 Dependabot PR。把 `dependabot_auto_merge` 设为 `false` 可保留更新、改用人工合并。生成的路线图和发布作业使用固定的 chrono-host-release 安装 Action。新仓以 Copier 本身的固定版本为起点，各使用仓随后由自己的 Dependabot 独立维护。新项目的默认配置为 Chrono Action 保留单组件 PR。开发环境仍可用 `tool_versions` 选择安装通道。

启用自动合并后，可选 `dependabot_compatible_only=true`。默认值为 false，保留已有的全部合格机器人 PR 自动合并策略。受限模式只为单次签名提交、单个直接 npm 或 Cargo 依赖申请合并，限主版本至少为 1 的稳定同主版本次版本和补丁升级。只读作业用固定的 Dependabot 元数据工具和事件提交核对版本及清单、锁文件路径。分组、0.x、预发行版、Actions、维护者变化和缺证都留给 Agent，读取失败时先查原始错误。只有申请固定提交自动合并的作业需要 contents 和 pull requests 写权限，两个作业均不检出 PR。保留目标分支的必需检查。策略只管新申请，切换时另核对已有待合并申请。

## Issue 与版本路线图

模板默认启用 `manage_roadmap`。在仓库的 **Issues → Milestones** 查看本仓路线图。新建或重开的事项保留已有里程碑。未分配事项进入 `.chrono-harness/release.json` 的 `version` 所对应的里程碑（例如 `v0.1.0`）。尚未制定版本计划或该版本已经正式发布时，事项进入 `Backlog`。维护者可以随时调整单项归属。PR 的 `Closes #123` 由 GitHub 在合入默认分支时关闭对应事项。

实际发布的测试版和正式版显示在对应版本的里程碑里。正式版公开且该里程碑开放事项为零时自动关闭。重开其中的事项会恢复里程碑。选择 `publisher_workflow` 时填写本仓发布工作流的名称，以接收 Actions 使用仓库令牌发布后的完成事件。手动运行 `Issue roadmap` 可从 GitHub 当前数据重算。工作流只在本仓读 Release 和写 Issues、Milestones。

发布工作流返回失败或超时时，路线图按 GitHub run ID 创建一条带 `release-failure` 标签的 Issue，保留提交及原尝试链接。同一运行重试成功会关闭该事项；新版本的修复可用 PR 的关闭引用关联原故障。

### 自动发布

`release_plan` 可以留空。选装后，Copier 将本仓的独立发布工作流和脚本写入宿主。宿主在 `.chrono-harness/release.json` 登记目标 `version`、开发分支检查的工作流 `check.file` 与名称 `check.name`。宿主可从本仓的 release.json 开始配置。

`kind: copier` 发布固定 Git 提交。使用方自行选择版本和更新时间。`kind: binary` 发布一个 Linux x86_64、macOS arm64 双平台命令，额外填写 `binary` 和宿主的 `build` 可执行文件路径。工作流给该入口传入平台和输出目录；入口执行产品自己的构建与验收并将文件写为 `<binary>-<platform>`。下游按固定版本、下载地址和两个 SHA-256 安装。

dev 落地检查通过后，工作流以该次检查的运行号发布预览。维护者在本仓 dev 上派发 Release 工作流，在 `preview` 中填写已公开的预览标签。发布工具核对预览、对应提交和本仓检查，快进 main 并从同一提交发布正式版。二进制正式版沿用已经验证的预览字节。发布新版本时在 dev 更新目标版本。

二进制宿主设置 `release_plan.dependabot_pin: true` 后，正式发布作业用本仓权限把已公开的版本、两个平台的下载地址及 SHA-256 写入本仓 `component-actions/stable` 分支的 `mise.toml`。需要恢复某次公开发行时，在具有本仓写权限的检出中运行：

```sh
python3 .github/release/publish_pin.py --repository "$repository" --source-sha "$release_commit" --tag "$tag"
```

使用独立发布工作流的二进制仓可在原发布步骤登记 `--binary`，由同一命令核对公开标签和双平台资产后更新安装配方。

下游用 `uses: owner/repo@完整配方提交` 调用复合 Action。新版 Action 用 Python 3.11 或更新版读取配方，下载当前平台的固定资产并核对 SHA-256，通过 `executable` 输出提供本地命令。需要下游步骤按命令名调用时设置 `add-to-path: true`。配方分支是独立提交历史，未打源码版本标签。Dependabot 通过已有的 `github-actions` 生态更新这个固定 SHA。回退更新提交即可恢复旧版本。如需停用该组件的自动更新，在下游 `github-actions` 配置的 `ignore` 中填写其 `dependency-name`（例如 `chrono-harness/chrono-harness-pr`）。[example 的安装与验收](https://github.com/chrono-harness/chrono-harness-example/pull/673)

启用 `generate_check` 的仓库可在 `check_component_actions` 选择业务检查实际从 PATH 调用的命令。可选项由已选组件和已发布的安装 Action 决定。CI 从工作流固定的 Action 安装这些命令，其余工具由 mise 安装。默认的 Dependabot 配置为每个所选组件单独建组。自定义 `dependabot_updates` 的仓库在自己的 GitHub Actions 配置中保持独立分组。开发者继续用 `harness-setup` 安装本地选定版本。

Copier 源码产品可选 `version_policy: next_patch`。新提交在最高已公开正式版上递增补丁。需要次版本或主版本时，将仓内 `version` 提高到对应目标。路线图将新事项分配到同一版本里程碑。已经正式发布的提交或其祖先再次收到事件时直接结束。默认的 `explicit` 采用仓内版本，二进制产品沿用原生程序的版本声明。

本仓在 `release.json` 中启用 `check.pr_check_landings`。GitHub 完成 Dependabot 的普通 PR 检查时，`Dependabot landing` 核对已开启的自动合并、固定 PR head 和真实合并记录，再对合并提交执行本仓检查。Release 用同一 PR 检查的运行号命名预览，并在晋升时重读两个工作流的具体尝试、PR 和合并提交。

### 从已合并的依赖 PR 恢复落地检查

在 Copier 仓的检出中运行以下命令。第一个参数是宿主仓，第二个是 Dependabot PR 编号。命令通过已登录的 `gh` 查找该合并提交的原始 CodeQL 运行，使用已部署工作流的同一套规则核对 PR、合并者、两个父提交和 run/attempt。

```sh
python3 .github/recover_landing.py chrono-harness/chrono-harness-judge-ci 88 --dispatch check-landed-dependency.yml
```

Copier 自身使用 `copier.yml`。省略 `--dispatch` 可只读取来源。JSON 中的 `existing` 列出 GitHub 已记录的运行、链接及实际状态，`dispatched` 给出本次请求的回执。收到运行完成事件后，按回执核对落地作业和原始产物。派发连接中断时，以打印出的仓库、工作流和 CodeQL ID/attempt 核实 GitHub 是否已经受理。GitHub 记录请求前，并发派发者可能同时提交请求。

## 开发模板

模板选项在 `copier.yml`，写入宿主的文件在 `scaffold/`。修改模板后，从仓库根目录运行 `./tests/check.sh`。

Copier 首次渲染从模板内的 `.chrono-harness/published-rules.en.json` 和 `.chrono-harness/published-rules.json` 读取发布数据。本仓安装选中新版 chrono-instructions 后，运行 `mise run refresh-template-rules` 从该发行的 `publish-rules` 输出刷新快照，并通过本仓自检核对首份指南。下载模板后，本地首次生成可以离线进行。

本仓自检将渲染副本交给比较和更新检查。在 Git 关联工作树中，副本位于工作树的 `copier-renders/`。托管工作树的宿主把该业务目录登记为可回收，独立维护任务回收到期工作树时一起清除中断遗留的副本。GitHub Actions 使用作业的 `RUNNER_TEMP`。源码归档及重定向的渲染目录使用 `TMPDIR`（缺省 `/tmp`），由临时目录持有者维护。


### 严格宿主的 CI 安装及标签发布

使用自有 CI 的 Rust 宿主可以给 `strict_host_adapters` 只填 `verus_macro_crate`。Copier 将所选模板文件的校验生成到 `.chrono-harness/ci/host_adapters.rs`。宿主把实际部署的 `.chrono-harness/install-tools.sh`、选用的 mise 配置及路线图工作流登记到该根，将整根 Verus 验证与原生 Rust 测试加入同一受影响操作。原生测试使用 `sha2 = "0.10"` 读取部署脚本的 SHA-256，使用 `toml` 读取所选的 mise 配置。证明根判断实际摘要是否等于 Copier 按本仓回答渲染的预期摘要。变更回答后重新生成。脚本的选版、下载和安装行为分别由安装命令及其实际使用方验收。

选择路线图、严格适配器和 GitHub Actions 版本更新的宿主，可设置 `roadmap_actions_lock: true`。用 GitHub 的 `gh actions-lock .github/workflows/issue-roadmap.yml` 登记现役工作流，将该工作流和 `.github/workflows/actions.lock` 一起提交，并在运行部署适配器的 Rust 测试项目中提供 `serde_yaml`。验证器从锁中读取 checkout 引用并核对 GitHub.com 仓库身份。两个安装步骤须固定到同一个 host-release 提交，工作流其余字节须与所选模板一致。GitHub Actions 在运行时核验锁定提交的可达性。没有选择此选项的严格宿主继续逐字节核对所选模板。


采用 shell 的 mise 安装入口、`source → build → publish` 标签工作流且启用严格 FILEMAP 的 Rust 工具仓，可以设置 `strict_host_adapters`。填写发布二进制名 `binary`、工作流实际安装的有序命令清单 `ci_tools` 和测试项目已有的 Verus 宏导出 crate 名 `verus_macro_crate`。模板生成 `.chrono-harness/ci/host_adapters.rs`。默认完整安装也使用该证明根检查实际部署的安装入口。

本宿主把安装入口、发布 workflow 及生成的绑定根登记为 program，关联同一次受影响的整 crate Verus 操作与专属 Cargo 行为检查。Cargo 测试目标直接使用同一文件，本配置的测试项目使用 dev-dependencies `toml = "0.9"`（parse、serde、std）、`serde_yaml = "0.9"`、`tree-sitter = "0.25"` 和 `tree-sitter-bash = "0.25"`，分别读取实际工作流、安装脚本和发布命令。Verus 检查管理器选择、顺序和前置作业条件；实际 POSIX 和 GitHub 行为需要下游运行验收。源绑定固定当前 manager 表、平台摘要、选装工具、发布程序与 tag 参数。模板支持的两个固定上游版本为 host-bootstrap v0.1.0-alpha.15 的 `ci-install-table-v1 manager` 和 host-release v0.1.0-alpha.21 的 `check-pushed-tag`。

选装严格检查且生成 mise 清单时，同一验证根读取宿主真实 TOML。请将该清单登记为 program，指向该根。setup 验收检查本仓工具选择、安装与刷新指令的顺序。工具发行标签与摘要由宿主安装流程验证。 已选择组织工具时，将同目录的 selected-chrono-harness.toml 也连接到该验证根及原生测试。模板从同一张平台表生成实际下载资产后缀和本地选择中的摘要位置。Verus 核两平台的对应关系，原生检查读取实际 TOML 的完整 URL 和 checksum 表达式。mise 的模板求值与下载以真实安装结果验收。

启用严格适配器和路线图时，将 `.github/workflows/issue-roadmap.yml` 登记为 program 并连接验证根与原生测试。测试项目的 dev-dependency `sha2 = "0.10"` 用于核对实际工作流与所选模板的内容。工作流直接运行已安装的 `chrono-host-release sync-release-issue` 和 `sync-roadmap`。GitHub 读写、故障恢复、里程碑判定与相应的 Rust 测试和证明均由 host-release 维护。

普通长期主检出使用本仓已选装的 host-bootstrap 在 `target/native-checks/` 内建立一次检查的私有目录。成功后立即释放，失败或强制中断的材料留给调试与转存。开发者可在窗口内复制到独立存储。本仓的 `mise run harness-maintain-checks` 执行一轮回收，处理超过 24 小时且使用方已退出的检查目录。只有实际执行这一轮后才能核对删除结果。

在实现 PR 中更新本产品能力的行为、验收条件和前置依赖。可在组织入口运行 `mise exec -- chrono-spec list copier` 浏览本仓条款。[中文规范](spec/catalog.zh-CN.json) · [英文原件](spec/catalog.json) · [SPEC 协议](https://github.com/chrono-harness/chrono-harness-main/blob/dev/spec/graph.md)
