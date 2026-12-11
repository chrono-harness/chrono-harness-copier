# 模板渲染、安装器选择与目标路径

| 文件 | 负责方及输入 | 当前使用方与操作 | 成本 |
| --- | --- | --- | --- |
| `spec/catalog.json` | Copier。产品版本路线图和实际发布记录 | 开发者按稳定 ID 查找依赖与验收，入口仓读取固定提交的产品规范 | 未知 |
| `.github/checkout_landed.py` | Copier。读取固定 dev 检出、候选合并 SHA 和已核实的第一父提交 | 本仓两个落地工作流在执行安装或业务代码前核对 Git 祖先和实际检出。测试模拟 Git，包括祖先或第一父不匹配 | 无额外网络接口，操作本地 Git 历史 |
| `.github/workflows/dependency-landing.yml` | Copier。本仓已完成的普通 Dependabot PR 检查，调用共享选择器核对固定 head、合并记录及 Git 父提交 | 以只读权限检查合并提交。Release 用固定上下游 attempt、作业和原始 PR/commit 响应重新核对来源 | 依赖 PR 成功时调用 GitHub API，命中后运行一次本仓检查 |
| `.github/recover_landing.py` | Copier。输入为宿主仓库、已合并 PR 编号和可选工作流文件名。使用 `.github/landed_dependency.py` 核对 GitHub 原件 | 维护者恢复依赖更新的落地检查。`tests/test_landed_dependency.py` 模拟 GitHub 命令并验证派发、复用和歧义结果 | 按一次恢复读取 PR、固定提交和相关运行，使用已有 gh 权限 |
| `verification/install_target.rs` | Copier。`program`，证明根为该文件。输入是访问顺序及 Shell 的路径观察 | `tests/check.sh` 编译整 crate，执行边界证明，再运行同一编译结果生成模板片段 | 未知 |
| `verification/install_selection.rs` | Copier。由 `verification/install_target.rs` 整根编译。输入为禁用工具、覆盖存在性、平台、解析器页终态和成功校验后是否含动态选项 | 两个安装器使用同一编译程序生成的 Shell 函数，独立边界预期同时运行 | 每次检查生成一次 |
| `.chrono-harness/install-policy.sh` | 同一证明编译程序以 `--selection` 生成 | 自装脚本直接读取，宿主模板直接嵌入。`tests/check.sh` 逐字比较 | 首装无需额外可执行文件 |
| `.chrono-harness/install-tools.sh` | 本仓安装入口。读取共享判据、mise 固定配方及外部程序的原始结果 | `mise run harness-setup` 和两平台 Install base tools 工作流。动态选择在成功后发布为完整 mise 覆盖 | 未知 |
| `install-target.jinja` | 上述整 crate 编译结果生成的数据。输入是全部角色与布尔观察组合 | `tests/check.sh` 比对字节。Copier 渲染时直接嵌入选装组织工具的安装器 | 每次验证生成一次，首次安装无额外可执行文件 |
| `scaffold/.chrono-harness/…install-tools.sh…jinja` | Copier。只在目标路径准入范围使用上述证明根，读取选装配置、固定片段与实际路径 | 实际宿主通过 `mise run harness-setup` 调用渲染安装器 | 文件观察成本未知 |
| `scaffold/.chrono-harness/…default-retention.json…jinja` | Copier 按 `local_check_retention` 生成。默认策略保留 24 小时 | 生成宿主的 `harness-setup` 使用模板固定的 runner 原子创建缺失策略，普通配置文件由宿主继续管理；日常检查使用宿主选定的 runner | 首次设置写入一个策略文件，指定其他 runner 时需另有固定二进制 |
| `verification/render_selection.rs` | Copier。 `program`，证明根 `verification/install_target.rs`。输入是工具在显式组件依赖中的成员关系、保留开关、检查入口选择、仓库名及版本观察 | 同次 `tests/check.sh` 验证整根、独立边界预期并编译生成 `render-selection.jinja` | 每次检查生成一次 |
| `verification/template_admission.rs` | Copier。 `program`，证明根 `verification/install_target.rs`，操作 `./tests/check.sh`。输入为保留秒数、报告数组与路径、严格适配器和 PR 观察 | 同次整根检查验证独立预期，生成供 Copier 渲染与 GitHub Actions 准入读取的表和表达式 | 每次检查生成一次 |
| `render-selection.jinja` | 同一证明编译程序以 `--render-selection` 枚举布尔输入，按原结果生成数据 | `copier.yml`、`render-tools.jinja` 实际读取。检查逐字对照，源码发行包含该文件 | 渲染无需额外可执行文件 |
| `render-tools.jinja` | Copier 渲染适配器。读取 `copier.yml` 的组件依赖、宿主回答及生成数据 | `tool-catalog.jinja` 读取工具并集。生成路径、mise 任务、安装脚本、版本 validator 读取同一决定；从 generate_check、features、check_command 推导登记式检查选择 | 未知 |
| `copier.yml` | Copier 选项、依赖和问题次序。仓库名、仓默认通道与逐工具覆盖校验读取已证明结果 | Copier 9.19.1 的 `copy`、`update`，example 的 `Template adoption / copier` 验收实际采用 | 未知 |
| `scaffold/.github/workflows/…dependabot-auto-merge.yml…jinja`、`.github/workflows/dependabot-auto-merge.yml` | Copier。输入为更新列表、部署选项和目标分支。工作流消费 GitHub PR 观察与已证明的表达式 | 本仓及启用该选项的宿主。检查核对不部署、默认分支、明确分支和本仓投影的字节 | PR 入选时一次现有合并请求 |
| `tool-catalog.jinja` | Copier。读选中工具与各工具固定配方 | 实际渲染的 mise 配方、安装器和严格宿主适配器 | 未知 |
| `scaffold/.github/workflows/…harness-check.yml…jinja` | Copier。读取业务检查配置及已登记的 Action 安装工具 | 生成检查的宿主执行工作流。所选命令使用各自固定 Action 的校验配方，业务检查从 PATH 调用 | 每个所选组件下载当前平台的一份资产 |
| `tests/check.sh` 的渲染检查 | Copier。以固定候选运行原正常入口，核对编译生成字节、选择、首错、更新与宿主指令 | 本地、Copier CI、发行来源检查 | 未知 |
| `tests/check_render.py` | Copier。读取已生成的空、默认和显式选装宿主 | `tests/check.sh` 核对配置、文件和任务结果，Python 开启优化时执行同一组断言 | 未知 |
| `tests/check_update.py`、`tests/requirements.txt` | Copier。固定的 Copier 渲染器提供切换前后的文件，merge3 为宿主指南用例提供内存中的 Git 合并替身 | `tests/check.sh` 核对宿主追加文字、选装变化与冲突。真实 Copier 更新走 README 的宿主更新入口 | 未知 |
| `tests/test_install.py` | Copier。输入为实际渲染的固定选版和动态选版安装器，以及命令替身 | `tests/check.sh` 执行，断言错误文本、首错、原件、安装选择和恢复边界 | 未知 |

本地与 Copier CI 使用 `./tests/check.sh`。证明在该入口运行
`mise exec -- verus --no-cheating --no-external-by-default --compile --edition=2021`，
输出写入该次检查的临时目录。mise 配方固定 Rust 1.95.0 及 Verus、随附 vstd 和宏
`0.2026.04.24.f8e1704`。此仓检查入口直接执行证明、对照生成物并验证渲染行为，失败即退出。

外部接口是 POSIX Shell 的 `test -L/-e/-d/-f`、路径字符串相等、原有的三组 glob
及其展开顺序，以及 `fail` 的 stderr 和退出 1。生成器只序列化 Verus 给出的检查顺序、
表项和拒绝类别。空 glob 的未匹配文字仍以路径观察处理，悬空符号链接由 `-L` 提供。
证明范围是这些观察到准入和拒绝类别的映射以及固定访问顺序。实际渲染测试检查
Shell 的路径观察、调用结果、首错和错误后恢复。


渲染判据的外部输入来自 Copier 的答案类型与提问顺序、Jinja 的列表拼接、成员观察、去重及 Python 正则匹配。组件依赖由 `copier.yml` 声明。模板把已有依赖中的成员关系、两个保留请求和覆盖键是否存在交给生成的布尔表。该表给出工具成员、安装入口、两类保留组合、仓库名准入和覆盖准入。逐工具覆盖先经准入，再选择覆盖或仓默认通道。模板按这个结果生成实际路径和安装记录。Copier 的 Git 三方更新及冲突提示由现行 `update` 实测，属于外部接口。

保留秒数使用 Copier 的任意精度整数和与 `u64::MAX` 的比较。报告使用 JSON 类型、精确字符串去重、路径前缀、斜杠分段和禁用字符匹配。严格适配器使用 YAML 映射和键成员、名称语法匹配、列表类型与逐项相等观察。生成表决定最先拒绝的类别；渲染继续按原提问次序访问各字段。GitHub 提供真实事件及基础分支、作者、同仓、fork、草稿观察和表达式求值。生成器对五个 PR 观察的全部组合核对投影，模板用声明分支或 GitHub 默认分支提供基础分支。GitHub 继续负责令牌权限、分支保护、固定 head 和合并。

## 安装提交、依赖落地与发布

| 文件 | 负责方及输入 | 当前使用方与操作 | 成本 |
| --- | --- | --- | --- |
| `verification/delivery.rs` | Copier。program，整 crate 根 `verification/install_target.rs`，操作 `./tests/check.sh` | 使用同一编译结果运行独立预期，并以 `--delivery` 投影已证明的有序判据供落地及发行脚本使用 | 每次检查生成一次 |
| `.chrono-harness/install-target.sh` | 同一整根以 `--self-install-target` 投影生成安装器已使用的 `Target::Versions` | 本仓 `harness-setup` 在安装前及提交前读取。检查逐字比较，原生两平台作业执行自安装 | 首装读取一个 Shell 片段 |
| `scaffold/.github/…delivery_decisions.py…`、`.github/delivery_decisions.py` | Copier。前者是生成投影，后者是本仓使用的相对链接。渲染只在启用落地检查或发布时分发 | 两个落地脚本和发布脚本直接调用。检查比对整根输出、本仓和渲染文件 | 每个实际运行的入口导入一次 |
| `scaffold/.github/…landed_dependency.py…`、`.github/landed_dependency.py` | Copier。后者为相对链接。读取 GitHub 的事件与固定 attempt、PR、Git 父提交 | 本仓 Copier workflow 和启用落地检查的宿主。整根证明和现有回放测试由 `./tests/check.sh` 执行 | GitHub API 读取随关联 PR 页数而变 |
| `scaffold/.github/…landed_report.py…` | Copier。读取宿主登记的报告路径、响应、保留引用与两条原流 | 渲染的落地工作流与 `tests/test_landed_dependency.py`。同次整根检查验证发布与原流判据 | 原报告和双流读取消耗取决于登记上限 |
| `.github/release/plan.py`、`.github/release/publish.py` 及 scaffold 中的同名发行脚本 | Copier。读取发布登记、事件来源、预览说明、固定标签及 GitHub 的现役公开状态 | 本仓 Release 与启用发行的宿主直接使用。整根检查及发行原回放测试验证投影调用 | 工作流查询返回空列表时，按固定提交分页读取仓库运行，每页最多 100 条 |
| `.github/workflows/publish-component-action.yml` | Copier。读取调用仓登记的工具名、同一发行中的配套工具名和公开正式标签 | 使用调用仓的内容权限生成固定安装 Action | 每次一次发布器检出和本仓固定 Action 的校验器下载 |
| `scaffold/.github/…/publish_pin.py` | Copier。读取已发布的标签、源码和平台摘要。所有登记命令均提供 Linux ARM64 资产时，验证并登记该平台 | 发布方提交本仓稳定分支的安装配方。Judge Projects 的三平台发布作业消费 Runner 和 Judge Registration 的固定配方 | 每个新正式版一次 Git 数据写入。每个 ARM64 命令多一次本地资产解析 |
| `tests/test_publish_pin.py` | Copier。模拟 GitHub 命令及解析器 | 登记检查验证初次创建、更新、重放、平台保留与同版本摘要保护 | 按用例执行 |
| `scaffold/.github/workflows/…release.yml…jinja` | Copier。读取 dependabot_pin 配置 | 选装的二进制发布作业在正式发行后提交已验证安装配方 | 一次进程调用 |
| `scaffold/.github/…/setup-component.yml` | Copier。模板固定组件名，发行分支提供平台配方 | 下游读取固定配方并校验后使用二进制。可要求将已验证的命令加入后续步骤的 PATH | 每个已登记工具一次平台资产下载 |
| `tests/fixtures/adoption-run.json` | Copier。摘录 [#204 的示例采用运行，第 1 次尝试](https://github.com/chrono-harness/chrono-harness-example/actions/runs/46937333003/attempts/1) | `tests/test_release.py` 重放工作流列表漏项时的固定提交查询 | 一个小型 JSON fixture |
| `tests/fixtures/landed-dependency.json` | Copier。固定 #108 的 GitHub CodeQL、关联 PR 与合并原记录投影 | `tests/test_landed_dependency.py` 与 `tests/test_release.py` 模拟 API 边界 | 一个小型 JSON fixture |

| `copier.yml` 和 `scaffold/.chrono-harness/` 中按 render-tools.jinja 的 registered_check 决定生成的 JSON | Copier。输入为宿主的工具选择、检查命令、平台和分支 | runner 读取 config、检查配置和工作树配置。registration、FILEMAP、projects、CI 和 workflow 登记共同向本地与 PR 提供实际检查 | 每次新项目渲染一次，运行按变更选择 |
| `scaffold/.chrono-harness/` 下生成的 check-installation.sh、ci/bootstrap.sh、ci/host_adapters.rs 及生成的 harness-check.yml | Copier 与已固定的 chrono-ci。输入是工具安装、当前宿主和登记的输入事件 | CI 启动器安装并绑定命令，校验脚本检查规则、PR 配置及原生工作流，Verus 操作使用宿主的编译输入 | 每次选中安装检查时发生，耗时随平台变化 |

外部观察由 POSIX `test -L/-e/-f`、GitHub JSON、正则匹配、POSIX 路径和文件元数据提供。
Runner 保留的原件由 `retained-artifacts-v1` 校验并返回，发行标签、版本、验收和完整发布状态由固定的
`chrono-host-release` 命令判定。Python 将这些观察按原访问顺序交给投影，继续负责 GitHub 及
Runner I/O。发布脚本的序列化和原错误均由原生产入口消费。
