# 模板渲染、安装器选择与目标路径

[English](template-implementation.md) · [接入和维护](../README.zh-CN.md) · [中文规范](../spec/catalog.zh-CN.json)

## 从问题到宿主

`copier.yml` 读取语言和选项。英文宿主的主指南和表单用英文，旁边的 `*.zh-CN.*` 文件提供中文。中文宿主沿用中文入口并提供 `*.en.*`。来源说明分别用 `.md` 和 `.zh-CN.md`。两份规范的条款顺序、依赖和证据相同，验收绑定指向英文原件。修改文案后一起核对生成文件、登记和链接。

| 文件 | 负责方及输入 | 当前使用方与操作 | 成本 |
| --- | --- | --- | --- |
| `spec/catalog.json` | Copier。产品版本路线图和实际发布记录 | 开发者按稳定 ID 查找依赖与验收，入口仓读取固定提交的产品规范 | 未知 |
| `.github/checkout_landed.py` | Copier 转交给固定的 `chrono-host-release checkout-dependency-landing`。输入为受保护的 dev 检出、候选合并提交和第一父提交 | 两个落地工作流在运行已选代码前验证祖先、第一父提交和检出结果。Host Release 的 Rust 测试模拟 Git | 仅操作本地 Git 历史 |
| `.github/workflows/dependency-landing.yml` | Copier。本仓已完成的普通 Dependabot PR 检查，调用共享选择器核对固定 head、合并记录及 Git 父提交 | 以只读权限检查合并提交。Release 用固定上下游 attempt、作业和原始 PR/commit 响应重新核对来源 | 依赖 PR 成功时调用 GitHub API，命中后运行一次本仓检查 |
| `.github/recover_landing.py` | Copier 转交仓库、PR 和可选的 `--dispatch WORKFLOW` 给 `chrono-host-release recover-dependency-landing` | 固定 CodeQL 尝试后只识别、复用相同记录或派发一次。Host Release 的 Rust 测试模拟分页、历史运行和命令回执 | 使用已有 gh 权限 |
| `verification/install_target.rs`、`verification/install_selection.rs` | Copier。整根验证渲染选项与两平台配方 | `tests/check.sh` 比对实际生成的数据并核对安装请求 | 每次检查编译一次 |
| `.chrono-harness/install-tools.sh`、`.chrono-harness/installer/` | Copier。宿主入口从真实脚本旁读取固定配方和安装请求，调用目录决定安装目标。外部调用保持原辅助文件的读取顺序，先检查 `install-policy.sh`，再检查 `install-target.sh` | `mise run harness-setup` 用 Rust 解析工具、核对安装字节、发布选版和绑定命令 | 按平台下载一份发行程序。[固定资产和 SHA256SUMS](https://github.com/chrono-harness/chrono-harness-distribution/releases/tag/v0.1.16-alpha.1) |
| `scaffold/.chrono-harness/…install-tools.sh…jinja`、`render-installer-directory.jinja`、`…/installer/request.json` 和 `fetch.sh` | Copier。读取选装工具、仓库和通道 | 选装组织工具的宿主调用同一发行二进制。其余宿主直接执行 mise 安装 | 每个选装宿主一个静态请求和下载脚本 |
| `scaffold/.chrono-harness/…default-retention.json…jinja` | Copier 按 `local_check_retention` 生成。默认策略保留 24 小时 | 生成宿主的 `harness-setup` 使用模板固定的 runner 原子创建缺失策略，普通配置文件由宿主继续管理；日常检查使用宿主选定的 runner | 首次设置写入一个策略文件，指定其他 runner 时需另有固定二进制 |
| `verification/render_selection.rs` | Copier。 `program`，证明根 `verification/install_target.rs`。输入是工具在显式组件依赖中的成员关系、保留开关、检查入口选择、仓库名及版本观察 | 同次 `tests/check.sh` 验证整根、独立边界预期并编译生成 `render-selection.jinja` | 每次检查生成一次 |
| `verification/template_admission.rs` | Copier。 `program`，证明根 `verification/install_target.rs`，操作 `./tests/check.sh`。输入为保留秒数、报告数组与路径、严格适配器和 PR 观察 | 同次整根检查验证独立预期，生成供 Copier 渲染与 GitHub Actions 准入读取的表和表达式 | 每次检查生成一次 |
| `render-selection.jinja` | 同一证明编译程序以 `--render-selection` 枚举布尔输入，按原结果生成数据 | `copier.yml`、`render-tools.jinja` 实际读取。检查逐字对照，源码发行包含该文件 | 渲染无需额外可执行文件 |
| `render-tools.jinja` | Copier 渲染适配器。读取 `copier.yml` 的组件依赖、宿主回答及生成数据 | `tool-catalog.jinja` 读取工具并集。生成路径、mise 任务、安装脚本、版本 validator 读取同一决定；从 generate_check、features、check_command 推导登记式检查选择 | 未知 |
| `copier.yml` | Copier 选项、依赖和问题次序。仓库名、仓默认通道与逐工具覆盖校验读取已证明结果 | Copier 9.19.1 的 `copy`、`update`，example 的 `Template adoption / copier` 验收实际采用 | 未知 |
| `scaffold/.github/workflows/…dependabot-auto-merge.yml…jinja`、`.github/workflows/dependabot-auto-merge.yml` | Copier。输入为更新列表、部署选项和目标分支。工作流消费 GitHub PR 观察与已证明的表达式 | 本仓及启用该选项的宿主。检查核对不部署、默认分支、明确分支和本仓投影的字节 | PR 入选时一次现有合并请求 |
| `verification/compatible_update.py`、`tests/checks/src/compatible.rs`、`tests/fixtures/compatible-update.json` | Copier 在受限模式中安装固定版本的 Host Release。Python 将调用交给 `chrono-host-release classify-compatible-update`。只读作业从事件、固定 fetch-metadata 输出和事件 head 的提交响应取证，不检出 PR | 仅通过时追加 eligible=true。原 `tests/test_landed_dependency.py` 的七个用例通过 Rust 检查器调用同版库，以模拟 gh 验证申请、拒绝、超时与失败 | 每个入选 PR 取得一次固定程序、读取一次元数据和一次提交，耗时未知 |
| `tool-catalog.jinja` | Copier。读选中工具与各工具固定配方 | 实际渲染的 mise 配方、安装器和严格宿主适配器 | 未知 |
| `scaffold/.github/workflows/…harness-check.yml…jinja` | Copier。读取业务检查配置及已登记的 Action 安装工具 | 生成检查的宿主执行工作流。所选命令使用各自固定 Action 的校验配方，业务检查从 PATH 调用 | 每个所选组件下载当前平台的一份资产 |
| `tests/check.sh` 的渲染检查 | Copier。以固定候选运行原正常入口，核对编译生成字节、选择、首错、更新与宿主指令 | 本地、Copier CI、发行来源检查 | 未知 |
| `tests/check_render.py`、`tests/checks/src/render.rs` | Copier。读取已生成的空、默认和显式选装宿主 | `tests/check.sh` 核对配置、文件和任务结果，原 Python 命令把 16 个宿主目录按原顺序交给 Rust | 未知 |
| `tests/check_update.py`、`tests/checks/src/update.rs`、`tests/checks/src/policy.rs` | Copier。固定的 Copier 渲染器提供切换前后的文件，diffy 合并这三份实际指南文本，Verus 校验合并后逐字节保留宿主追加文字 | `tests/check.sh` 核对宿主追加文字、选装变化与冲突。真实 Copier 更新走 README 的宿主更新入口 | 未知 |
| `.github/roadmap.cjs`、`tests/roadmap.test.cjs`、`tests/roadmap/` | Copier 和启用路线图的渲染宿主。两个原异步导出转交 Rust，调用者提供 GitHub 客户端。原 Node 测试命令用按锁文件构建的 Rust 程序 比较请求、退出状态和客户端异常 | `node --test tests/roadmap.test.cjs` 运行五组历史场景。测试输入为 `tests/fixtures/roadmap-calls.json`，测试程序从锁定的 Cargo 清单构建，目标为本机平台 | 未知 |

本地与 Copier CI 使用 `./tests/check.sh`。证明在该入口运行
`mise exec -- verus --no-cheating --no-external-by-default --compile --edition=2021`，
输出写入该次检查的临时目录。mise 配方固定 Rust 1.100.1 及 Verus、随附 vstd 和宏
`0.2026.12.06.d8ac11a`。此仓检查入口直接执行证明、对照生成物并验证渲染行为，失败即退出。

安装事务、目录与普通文件准入、校验后提交及外部命令失败恢复由 chrono-harness-distribution 的 Rust 实现、Verus 判据和命令替身回归覆盖。Copier 的实际渲染检查逐项比对宿主配方、请求和公开入口。

原生检查和 Worktree 维护要求选择全部组件，或只取消 `skills`，使原来全选的宿主继续可用。选择 skills 时，生成的规则默认开启契约，并在渲染前拒绝关闭契约的答案。无人值守时，即使 Copier 丢弃了无效答案，原先保存的关闭选择仍要送交校验。已有契约路径负责安装登记工具和配对的编译器。Skills 增加一个平台二进制。部分选装的宿主自行登记检查。安装工具本身无法证明项目策略。

渲染判据的外部输入来自 Copier 的答案类型与提问顺序、Jinja 的列表拼接、成员观察、去重及 Python 正则匹配。组件依赖由 `copier.yml` 声明。模板把已有依赖中的成员关系、两个保留请求和覆盖键是否存在交给生成的布尔表。该表给出工具成员、安装入口、两类保留组合、仓库名准入和覆盖准入。逐工具覆盖先经准入，再选择覆盖或仓默认通道。模板按这个结果生成实际路径和安装记录。Copier 的 Git 三方更新及冲突提示由现行 `update` 实测，属于外部接口。

保留秒数使用 Copier 的任意精度整数和与 `u64::MAX` 的比较。报告使用 JSON 类型、精确字符串去重、路径前缀、斜杠分段和禁用字符匹配。严格适配器使用 YAML 映射和键成员、名称语法匹配、列表类型与逐项相等观察。生成表决定最先拒绝的类别；渲染继续按原提问次序访问各字段。GitHub 提供真实事件及基础分支、作者、同仓、fork、草稿观察和表达式求值。生成器对五个 PR 观察的全部组合核对投影，模板用声明分支或 GitHub 默认分支提供基础分支。GitHub 继续负责令牌权限、分支保护、固定 head 和合并。

## 安装提交、依赖落地与发布

| 文件 | 负责方及输入 | 当前使用方与操作 | 成本 |
| --- | --- | --- | --- |
| `verification/delivery.rs` | Copier 在 `verification/install_target.rs` 证明共用的路径判断 | 模板准入调用路径判断。原 `--delivery` 命令仍可将旧判据写到标准输出 | 运行 `./tests/check.sh` 时验证 |
| `scaffold/.github/…landed_dependency.py…`、`.github/landed_dependency.py` | Copier 的模板文件和相对链接。转交原工作流参数和诊断格式给 `chrono-host-release select-dependency-landing` | 原命令保留。Host Release 的 Rust 测试用固定事件检查来源、权限、一次受保护合并及竞争读回。`./tests/check.sh` 核对模板开关和安装器 | API 读取随 PR 页数而变 |
| `scaffold/.github/…landed_report.py…` | Copier。转交原参数给工作流固定的 chrono-ci landed-report，读取器从宿主工作目录调用其 runner | 渲染的落地工作流与 `tests/test_landed_dependency.py`。渲染检查覆盖启用与关闭，启动器测试核对参数 | 原报告和双流读取消耗取决于登记上限 |
| `.github/release/plan.py`、`.github/release/publish.py` 及 scaffold 中的同名入口 | Copier 分发 Python 启动文件。两个入口调用 `diagnostics.sh` 获取 [v0.1.88](https://github.com/chrono-harness/chrono-harness-copier/releases/tag/v0.1.88) 中对应平台的 Rust 扩展，核对摘要后加载。扩展调用已安装的 `chrono-host-release` 执行计划或发布，业务进程把实际出错位置写入调用方的私有临时文件。原入口按当前解释器的标准库格式输出异常 | 本仓及启用 release_plan 的宿主运行原 python3 命令。host-release 处理固定发布登记和来源、GitHub 请求、写入顺序、失败诊断及工作流输出 | 外部读取与写入随已选计划、分页和资产数而变 |
| `tests/checks/src/diagnostics.rs` | `tests/check.sh` 按锁文件构建发行诊断扩展。Copier 工作流在 Linux x86_64 做完整检查，Linux arm64 和 macOS arm64 复用其中的诊断用例。 | 每台宿主在仓内和两个渲染项目中经两个 Python 入口加载候选库。Rust 替身提供库并拦截业务命令，另验原安装器拒绝缺件和错摘要。 | 每台宿主每轮保留一份候选库一天。公开发行的固定配方另行验收。 |
| `.github/workflows/publish-component-action.yml` | Copier。读取调用仓登记的工具名、同一发行中的配套工具名和公开正式标签 | 使用调用仓的内容权限生成固定安装 Action | 每次一次发布器检出和本仓固定 Action 的校验器下载 |
| `scaffold/.github/…/publish_pin.py` | Copier 保留当前 Python 解释器的 argparse 帮助与错误输出，再把已解析的选项和启动文件路径交给已安装的 chrono-host-release。Rust 读取标签、源码及资产，选择平台并更新固定安装 Action | 发布方提交本仓稳定分支的安装配方。Judge Projects 的三平台发布作业消费 Runner 和 Judge Registration 的固定配方 | 每个新正式版一次 Git 数据写入。每个 ARM64 命令多一次本地资产解析 |
| `tests/test_publish_pin.py` | Copier。模拟 Rust 发布器的进程边界 | 检查参数、模板位置、帮助与首个参数错误。GitHub 请求、并发和资产重放在 Host Release 的 Rust 测试中验证 | 按用例执行 |
| `scaffold/.github/workflows/…release.yml…jinja` | Copier。二进制作业用 `release-tool-step.jinja` 安装固定的 Host Release，读取已验提交、宿主构建配置和归档标识 | 两平台依次绑定提交、构建、上传并写入回执。发布作业按回执核对文件，正式发行后按 dependabot_pin 提交已验证安装配方 | 每个平台调用三个 Rust 命令，构建成本未知 |
| `scaffold/.github/…/setup-component.yml` | Copier。模板固定组件名，发行分支提供平台配方 | 下游读取固定配方并校验后使用二进制。可要求将已验证的命令加入后续步骤的 PATH | 每个已登记工具一次平台资产下载 |
| `tests/test_release.py`、`tests/checks/src/release_tests.rs`、`tests/checks/src/release_tests/` | unittest 按 `tests/fixtures/release-cases.txt` 保留原类名与方法。Rust 使用固定的 host-release 库和模拟 GitHub 请求执行发布断言 | 原单测命令及 `./tests/check.sh` 执行 45 个具名用例，覆盖工作流筛选、落地提交、采用、草稿和已发布资产 | `tests/checks.sh` 按锁文件在 `.chrono-harness/state/copier-tests` 构建检查器 |
| `tests/fixtures/landed-dependency.json` | Copier。固定 #108 的 GitHub CodeQL、关联 PR 与合并原记录投影 | `tests/test_release.py` 模拟发布来源。Host Release 的 Rust 模拟测试在负责仓持有来源样本 | 一个小型 JSON fixture |
| `copier.yml` 和 `scaffold/.chrono-harness/` 中按 render-tools.jinja 的 registered_check 决定生成的 JSON | Copier。输入为宿主的工具选择、检查命令、平台和分支 | runner 读取 config、检查配置和工作树配置。registration、FILEMAP、projects、CI 和 workflow 登记共同向本地与 PR 提供实际检查 | 每次新项目渲染一次，运行按变更选择 |
| `scaffold/.chrono-harness/` 下生成的 check-installation.sh、ci/bootstrap.sh、ci/host_adapters.rs 及生成的 harness-check.yml | Copier 与已固定的 chrono-ci。输入是工具安装、当前宿主和登记的输入事件 | 原 sh 入口调用按平台获取并校验的 chrono-host-bootstrap。ubuntu-packages.json 声明 Ubuntu 包与源，installation-checks.json 声明链接、命令与输出去向。Rust 按顺序安装、绑定并检查宿主，Verus 验证执行顺序和首次失败停止 | 每次选中安装检查时发生，耗时随平台变化 |

生成的两个 sh 入口在安装 mise 前用 curl 下载 chrono-host-bootstrap。启动脚本和生成的 mise 配方使用[模板清单](../tool-catalog.jinja)中的同一版本及平台摘要。`installer/fetch.sh` 只接受 HTTPS，用 shasum 核对 SHA-256 后运行。临时文件随命令结束清理。`tests/test-fetch.sh` 模拟下载和摘要计算，核对原错误与拒绝执行。

外部观察由 POSIX `test -L/-e/-f`、GitHub JSON、正则匹配、POSIX 路径和文件元数据提供。
Runner 保留的原件由 `retained-artifacts-v1` 校验并返回，发行标签、版本、验收和完整发布状态由固定的
`chrono-host-release` 命令判定。两个发行入口的 GitHub 请求、输出序列化和异常末行由 Rust 处理。落地记录读取器继续按登记读取 Runner 原件。

宿主沿用自身历史发布入口时，可把源坐标文件作为第三个参数传给 Rust 扩展的 `release_diagnostics.run(command, __file__, source_path)`。文件按 `lines.plan` 和 `lines.publish` 保存逐行诊断摘录，未展示的行可留空。每个 `sites` 成员由 Host Release 的回溯位置标识索引，值依次给出脚本名、函数名、起止行与起止列。扩展在渲染实际错误时读取此文件。生成宿主使用内置的 Copier 摘录。
