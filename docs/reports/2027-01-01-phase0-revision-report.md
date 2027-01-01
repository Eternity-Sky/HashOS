# HashOS T0 验收修订报告

> 编号说明（FIX-T1.1-01）：本文中提到的旧 Phase 1 任务编号 T1.2 已重命名为 LEGACY-PHASE1-02，与当前 T1 阶段编号无关。

- 任务编号：T0 验收修订（GAP-1 至 GAP-8）
- 日期：2027-01-01
- 分支：`reboot/v1.0`（修订提交 `c0f1598`）；PR #1 → `main`
- 状态：修订完成，PR 待负责人审阅合并；未进入 T1

---

## 1. b30c6f2 推送结果

- 推送前检查：`git status` 干净；`b30c6f2` 只包含 3 个文档文件（`docs/requirements/requirements-master.md`、`docs/architecture/restart-plan.md`、`docs/reports/2027-01-01-phase0-launch-report.md`）；对提交内容做敏感信息检索，仅找到“secret scanning / 私钥不进 CI”等文字描述，没有密钥。
- 推送命令：`git push origin main`，成功：`66f4681..b30c6f2  main -> main`。
- 远端 `main` 现在指向 `b30c6f29a8cdaaf4f482347f26a62cb23dcf3714`。
- 该推送触发的 `ci` 运行（run #3，push，main）：**completed / success**（创建于 2027-01-01T09:44:12Z）。

## 2. 新分支创建结果

- 从 `main`（b30c6f2）创建并切换到 `reboot/v1.0`。
- 修订提交 `c0f1598` 已推送到 `origin/reboot/v1.0`，本地已设置跟踪。
- 远端现有分支：`main`（b30c6f2）、`reboot/v1.0`（c0f1598）。
- 已创建 Pull Request #1：`reboot/v1.0` → `main`，标题 “docs: T0 acceptance revisions (GAP-1..GAP-8)”，状态 open，**尚未合并**。
- PR 地址：https://github.com/Eternity-Sky/HashOS/pull/1

## 3. GAP-1 至 GAP-8 修订情况

| 编号 | 修订内容 | 涉及文件 | 状态 |
|---|---|---|---|
| GAP-1 | 新增 §11“运行模式：标准模式与轻量模式”：给出两种模式在动画、阴影、半透明、合成重绘、过渡效果上的差异；明确共同约束——共享同一套 HashTheme 设计语言、轻量模式只减少动画/阴影/非必要效果、不改变布局与交互逻辑、不能退化成过时桌面、模式以主题令牌表达且可实时切换；hashwm-hashshell.md 增加模式令牌说明。后续按 FIX-T0-02 补充硬件模式推荐策略 | `docs/architecture/ARCHITECTURE.md`、`docs/architecture/hashwm-hashshell.md` | 已完成 |
| GAP-2 | 删除“GPG 私钥存 GitHub Secrets / CI secret 中的私钥”的旧描述；改为普通 CI 不接触长期签名私钥、不签名，正式发布在隔离签名环境离线签名 | `docs/architecture/phase1-plan.md`、`docs/architecture/debian-build.md` | 已完成 |
| GAP-3 | README 更新为真实阶段（Phase 1，T1.2 待批准）、开发分支、许可证、关键决策和完整文档索引 | `README.md` | 已完成 |
| GAP-4 | 新增 GPL-3.0-or-later 许可证文本（来自 SPDX 官方文本，共 232 行）；核对 `rust/Cargo.toml` 的 `license = "GPL-3.0-or-later"`，crate 通过 `license.workspace = true` 继承，声明与实际一致 | `LICENSE`（新增）、`README.md` | 已完成 |
| GAP-5 | `rust-toolchain.toml` 的 channel 由 `stable` 改为 `1.101.0`；`ci.yml` 的 Rust 安装步骤由 `dtolnay/rust-toolchain@stable` 改为 `@1.101.0` | `rust-toolchain.toml`、`.github/workflows/ci.yml` | 已完成 |
| GAP-6 | 新增 §12“显示管理职责边界：HashLogin / greetd / PAM”：greetd 管终端、会话与 PAM 调用；HashLogin 只做 greetd 图形 greeter（登录/锁屏界面），通过 greetd IPC 提交凭据；PAM 负责凭据校验与会话准备；同步更新桌面应用表、会话启动序列与锁屏描述 | `docs/architecture/ARCHITECTURE.md`、`docs/architecture/hashwm-hashshell.md`、`docs/architecture/technical-selection.md` | 已完成 |
| GAP-7 | 在 `docs/development.md` 写入“分支与合并规则”：main 只通过 PR 合入、禁止强推/删除、PR 需写任务编号与测试结果、过渡期先验证 PR/CI 再启用保护、单维护者阶段审批数设为 0；并在 PR 流程与 CI 实际验证后配置了 main 分支保护 | `docs/development.md`、GitHub 分支保护设置 | 已完成 |
| GAP-8 | 技术选型中 GUI 工具集与 HashFiles 改为“待验证项”；新增“待验证 UI 框架”表，保留 iced、Slint、egui（对照）和自研方案，列出待验证项与评估门槛，明确不提前选定 | `docs/architecture/technical-selection.md` | 文档整理已完成，技术决策延期至 Phase 3 原型验证（按 FIX-T0-01 修正状态表述） |

另外同步更新了 `docs/requirements/requirements-master.md`：REQ-LITE-006、REQ-BUILD-008 的状态说明更新为已解决；GAP-1 至 GAP-7 标为已解决，GAP-8 仅标为文档整理完成、技术决策延期至 Phase 3 原型验证（FIX-T0-01 修正）。

## 4. 新增和修改文件

新增：

- `LICENSE` — GPL-3.0-or-later 官方文本
- `docs/reports/2027-01-01-phase0-revision-report.md` — 本报告

修改（在 `reboot/v1.0` 提交 `c0f1598`）：

- `rust-toolchain.toml` — 固定 1.101.0
- `.github/workflows/ci.yml` — Rust 工具链步骤固定 1.101.0
- `README.md` — 阶段状态、分支、许可证、关键决策、文档索引
- `docs/architecture/ARCHITECTURE.md` — 版本状态、HashLogin 描述、§5 会话入口、§11 运行模式、§12 显示管理职责边界
- `docs/architecture/hashwm-hashshell.md` — 锁屏协同、模式令牌、会话启动序列
- `docs/architecture/technical-selection.md` — HashLogin/greetd 选型、待验证 UI 框架
- `docs/architecture/phase1-plan.md` — GPG 签名与风险表
- `docs/architecture/debian-build.md` — §3 签名策略
- `docs/development.md` — 固定工具链、分支与合并规则
- `docs/requirements/requirements-master.md` — 需求状态与 GAP 处理结果

删除：无。未修改旧报告与 Git 历史。

## 5. LICENSE 处理情况

- 新增根目录 `LICENSE`，内容为 GNU GPL v3 官方文本（取自 SPDX license-list-data 的 `GPL-3.0-or-later.txt`），232 行，含 “How to Apply These Terms”。
- `rust/Cargo.toml`：`license = "GPL-3.0-or-later"`；`rust/hash-theme/Cargo.toml`：`license.workspace = true`。二者与 LICENSE 一致。
- README 增加许可证链接。

## 6. Rust 工具链验证结果

- 本地安装工具链包含 `1.101.0-x86_64-pc-windows-msvc`；根目录 `rust-toolchain.toml` 固定 `channel = "1.101.0"`。
- 在 `rust/` 下实际执行：
  - `rustc --version` → `rustc 1.101.0 (4fe83d837 2026-12-22)`
  - `cargo fmt --all -- --check` → 通过（退出码 0）
  - `cargo clippy --workspace --all-targets -- -D warnings` → 通过（退出码 0）
  - `cargo test --workspace` → 6 passed，0 failed

## 7. CI 运行结果

- PR #1（`reboot/v1.0`，提交 `c0f1598`）触发的 `ci` 运行（run #4，event=pull_request）：**completed / success**；检查项 `fmt / clippy / test` 结论 success（2027-01-01T09:52:53Z 至 09:53:09Z），说明 CI 能正确在 PR 上触发并校验固定工具链。
- `main` 上 `b30c6f2` 的 `ci` 运行（run #3）：**completed / success**。
- 本报告提交（仅新增一个 Markdown 文件）会再次触发 PR CI；其结果以推送后的实际运行记录为准（交付消息中说明）。

## 8. main 分支保护配置结果

在 PR 流程与 CI 对 PR 的触发实际验证通过后，已通过 GitHub API 配置 `main` 分支保护，并回读确认生效：

- 要求 Pull Request：已启用（`required_pull_request_reviews` 存在），审批数 0（当前只有一名维护者，避免无法合并）。
- 要求状态检查：`fmt / clippy / test`（来自 GitHub Actions，`strict=false`）。
- 禁止强推：已启用（`allow_force_pushes.enabled=false`）。
- 禁止删除分支：已启用（`allow_deletions.enabled=false`）。
- 管理员豁免：`enforce_admins=false`，保留紧急情况下维护者绕过能力，避免开发流程被锁死。
- 未启用：线性历史、签名提交、锁定分支、会话解决要求。

## 9. 未解决问题

1. PR #1 尚未合并，等待负责人审阅；合并后 `reboot/v1.0` 的修订才进入 `main`。
2. 单维护者阶段 PR 审批数为 0、管理员可豁免；增加维护者后应提高审批要求并考虑启用 `enforce_admins`。
3. UI 框架（iced / Slint / egui / 自研）仍为待验证项，按 GAP-8 留待 Phase 3 原型对比，不提前选定。
4. HashLogin 的实际交互细节、锁屏与 greetd 之间的会话内集成方式，仍需 Phase 3 原型验证。
5. 未进入 T1（T1.2 等任务等待负责人进一步批准）。
6. 本地仓库提交作者使用全局 git 配置 `John Doe <johndoe@example.com>`；如需改为真实作者信息，请在后续提交前告知。

## 10. FIX-T0-01 / FIX-T0-02 合并前最终文档校正

提交：`f353144`（位于 `reboot/v1.0`，已推送到 PR #1，未合并）。

**FIX-T0-01（GAP-8 与 REQ-APP-005 状态修正）**

- `docs/requirements/requirements-master.md` 中 GAP-8 的处理结果改为：“文档整理已完成，技术决策延期至 Phase 3 原型验证。候选包括 iced、Slint、egui 和自研方案；technical-selection.md 已列为待验证项，未选定”，不再表述为已完成技术选型。
- REQ-APP-005 改为：HashLogin 是 greetd 的图形 greeter，架构关系按 ARCHITECTURE.md §12 执行并已确定；实际交互、锁屏集成与实现细节待 Phase 3 原型验证。删除了“与 greetd 的关系待原型评估”“实现路径待批准”的旧状态。
- 同步检查全文：`technical-selection.md` 的“待验证 UI 框架（GAP-8，尚未选定）”与本状态一致；本报告第 3 节 GAP-8 行与说明同步更新，无互相矛盾描述。

**FIX-T0-02（ARCHITECTURE §11 硬件模式推荐策略）**

新增“硬件模式推荐策略”小节，包含 7 条原则：评估可用内存；评估 GPU 与驱动能力；评估是否使用软件渲染；根据实际设备情况推荐标准模式或轻量模式；用户始终可以手动覆盖推荐，手动选择后不再被自动推荐覆盖；不写死未经实测的硬件阈值（阈值须来自 Phase 2/6 实测并记录测量环境）；推荐不意味着自动关闭用户功能。另写明推荐逻辑属于 HashSettings 与会话启动层、经 HashTheme 模式令牌生效，检测失败或信息不足时不给出推荐。

- `docs/requirements/requirements-master.md` 的 GAP-1 处理结果已同步补充硬件模式推荐策略；REQ-LITE-007 验收标准补充“用户可手动覆盖、不写死未经实测阈值、推荐不自动关闭功能”。
- 未改变已批准的核心架构。

**检查与验证**

- 修改文件：`docs/architecture/ARCHITECTURE.md`、`docs/requirements/requirements-master.md`（仅文档）。
- 本地 Rust 检查（`rust/`，固定工具链 1.101.0）：`cargo fmt --all -- --check` 通过；`cargo clippy --workspace --all-targets -- -D warnings` 通过；`cargo test --workspace` 6 passed / 0 failed。
- PR #1 对提交 `f353144` 的 CI 检查 `fmt / clippy / test`：**completed / success**。
- 本报告的更新提交会再次触发 PR CI，结果以交付消息中的实际运行记录为准。
- PR #1 仍未合并，等待负责人批准；未进入 T1。
