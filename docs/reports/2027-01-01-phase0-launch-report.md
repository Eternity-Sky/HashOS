# HashOS 项目正式启动报告

> 编号说明（FIX-T1.1-01）：本文中提到的旧 Phase 1 任务编号 T1.1、T1.2 已重命名为 LEGACY-PHASE1-01、LEGACY-PHASE1-02，与当前 T1 阶段编号无关。

- 任务编号：T0.1 / T0.2 / T0.3（含 T0.8 重启方案）
- 日期：2027-01-01
- 阶段：Phase 0 — 项目重新初始化

---

## 1. 完成情况

| 任务 | 内容 | 状态 |
|---|---|---|
| T0.1 | 检查 GitHub 仓库、分支、提交记录、目录、现有文档与 CI 记录 | 已完成 |
| T0.2 | 阅读旧项目文档，提取全部已确认决策 | 已完成 |
| T0.3 | 整理 HashOS 产品需求总表 | 已完成 |
| T0.8 | 制定旧代码归档与新项目初始化方案（未执行清理） | 方案已完成，待批准 |

**T0.1 审计结果**

- 仓库：`https://github.com/Eternity-Sky/HashOS`，public，创建于 2026-12-26 13:36 UTC，无描述、无 topics、无 LICENSE 文件、无 Release、无 tag。
- 分支：只有 `main`（未保护），HEAD `66f4681`，与远端一致。
- 提交历史（3 条，均为 Devin 机器人）：
  - `9fecfb3` 2026-12-26 Phase 0 架构文档 v1.0
  - `df18811` 2026-12-26 Phase 1 T1.1 仓库脚手架与 CI
  - `66f4681` 2026-12-26 在 T1.1 报告中记录 CI 成功
- 目录：`.github/workflows/ci.yml`、`AGENTS.md`、`README.md`、`rust-toolchain.toml`、`docs/architecture/`（10 份）、`docs/reports/`（2 份）、`docs/development.md`、`rust/`（workspace + `hash-theme` 最小库，6 个单元测试，零第三方依赖）。
- CI 记录核实：GitHub API 返回 `df18811` 与 `66f4681` 两次 `ci` 运行均为 `completed / success`。
- 安全设置：secret scanning 与 push protection 已开启；Dependabot 未开启。
- 本地工作目录：开始时为空（只有 `.freebuff`），不是 Git 仓库。已通过本地 SOCKS 代理克隆完整仓库到工作目录，并设置本仓库 `core.autocrlf=false`、代理与 openssl TLS 后端。工作区干净。
- 结论：仓库很新，Phase 0/1 早期工作已存在，**没有旧版实现代码**；旧文档与历史全部保留。

**T0.2 已确认决策提取（与启动指令核对）**

1. 基础：Debian 13 Trixie + Debian Stable 生态、Linux 上游内核、systemd、glibc、D-Bus、Wayland、XWayland、PipeWire、NetworkManager、Mesa、udev；x86_64 首发。
2. 桌面：Smithay 之上自主实现 HashWM；自主 HashShell（面板、Dock、工作区、窗口管理、启动器、通知中心、快速设置、锁屏、桌面设置、系统状态）；HashTheme 统一主题。
3. 应用：HashFiles、HashSettings、HashStore、HashTerminal、HashLogin、HashWelcome、HashTheme、HashUpdate、HashInstaller。
4. 语言策略：Rust 为主，C 仅必要底层，Python 构建自动化，Shell 集成，TypeScript 仅适合的独立 UI 模块。
5. 兼容：APT/dpkg/DEB、Flatpak、AppImage；不做专有包格式。
6. 国内化：默认简体中文、完整中文字体、Fcitx5、国内镜像源、中文安装向导/设置/文档，保留英文。
7. 构建：live-build 为主、GitHub Actions 自动化、QEMU 自动启动测试、Live USB、ext4 默认/Btrfs 可选、不买服务器、产物用 Actions Artifacts、GPG 私钥不进普通 CI。
8. 视觉：借鉴 macOS 成熟度但不照搬；禁止液态玻璃/毛玻璃/过度效果；哑光、实体色块、适度阴影、精确间距、统一图标、克制动画；浅色+深色；建立自有设计语言。
9. 轻量化：两种模式（标准/轻量），硬件推荐 + 手动切换；目标空闲内存 ≤1GB、冷启动 ≤25s、ISO ≤3.5GB，均为待实测目标。
10. 纪律：任务编号、验收标准、不删测试、不伪造结果、不改核心架构、不提交密钥、不破坏性操作、每任务汇报、发现架构问题先提方案。
11. 已有文档中已归档的决策：systemd 会话管理、XWayland 默认启用可关闭、ext4 默认 + btrfs 可选、不 fork GNOME/KDE、不用 Snap、自有应用双语等。

**T0.3 需求总表**：见 `docs/requirements/requirements-master.md`，共 9 大类、约 65 条需求，每条含编号、优先级、阶段、验收标准与状态。审计发现 8 项差距/冲突（GAP-1 至 GAP-8），已在该文档末尾列出，本轮未擅自改动既有架构文档。

## 2. 新增文件

- `docs/requirements/requirements-master.md` — HashOS 产品需求总表 v1.0（T0.3）
- `docs/architecture/restart-plan.md` — 旧代码归档与新项目初始化方案（T0.8）
- `docs/reports/2027-01-01-phase0-launch-report.md` — 本报告

## 3. 修改文件

- 无。既有文档、代码和 CI 配置均未改动。

## 4. 技术实现

- 通过 GitHub 集成与 API 完成仓库、分支、提交、CI 运行记录审计。
- 本地代理环境：使用本机 `127.0.0.1:10808`（SOCKS5）克隆仓库，Git 配置 `http.sslBackend=openssl` 规避 Windows schannel 吊销检查离线问题；配置仅作用于本仓库。
- 需求总表按“定位/设计/轻量化/架构/应用/兼容/国内化/构建/纪律”分类，状态区分“已确认 / 已归档 / 待批准”。
- 重启方案坚持保留全部历史、不覆盖 `main`、不执行任何删除。

## 5. 新增依赖

- 无（仅文档任务）。

## 6. 测试命令

- `git status --short --branch`、`git log --oneline`、`git ls-remote --heads origin`
- GitHub API：`/repos/Eternity-Sky/HashOS/actions/runs`（核实 CI 结果）

## 7. 实际测试结果

- 本地仓库与远端 `main` 同步，工作区干净（无未提交改动，新增文档提交前）。
- 远端仅 `main` 一个分支，无标签；HEAD `66f4681`。
- 两次 CI 运行均为 `completed / success`（与 T1.1 报告一致）。
- 本任务为文档任务，未运行 Rust 测试；既有代码未改动。

## 8. 尚未解决的问题

1. GAP-1：现有架构文档没有“标准模式/轻量模式”与硬件推荐设计，需在 T0.4 补充。
2. GAP-2：`phase1-plan.md` 写“GPG 私钥存 GitHub Secrets”，与“私钥不得进入普通 CI”冲突，需改为普通 CI 不接触私钥，签名走受保护环境或发布时人工签名。
3. GAP-3：`README.md` 阶段状态仍写“Phase 0 等待批准”，已过期。
4. GAP-4：仓库无 LICENSE 文件，Cargo 声明 GPL-3.0-or-later，许可证需确认。
5. GAP-5：`rust-toolchain.toml` 使用浮动 `stable`，建议决定是否锁定版本。
6. GAP-6：HashLogin 与 greetd 的关系（T1.1 报告遗留问题一并存在）。
7. GAP-7：`main` 分支无保护。
8. GAP-8：HashShell/HashFiles UI 框架（iced/slint/自研）未定。

## 9. 下一步计划

- 等待本报告验收后进入 T0.4：按已确认决策修订架构文档（补轻量模式、修正 GPG 方案、更新 README 状态）。
- T0.5 目录结构落地检查、T0.6 AGENTS.md 修订、T0.7 路线图与阶段验收机制。
- Phase 1 后续按计划推进 T1.2 等任务；所有新增提交先在分支上进行。

## 10. 需要批准的事项

1. 是否批准本《HashOS 项目正式启动报告》与需求总表 v1.0。
2. 是否同意 T0.8 重启方案：保留全部历史 + 可选打归档标签 `archive/pre-launch-2026-12`；从 `main` 切出 `reboot/v1.0` 分支推进 Phase 0 剩余任务，经 PR 合入 `main`。
3. 是否启用 `main` 分支保护。
4. 许可证选择并补 `LICENSE`（建议 GPL-3.0-or-later，与 Cargo 声明一致）。
5. 是否锁定 Rust 工具链具体版本（如 `1.101.0`）代替浮动 `stable`。
6. GAP-2 的 GPG 签名方案修订是否确认。

## 11. 本轮未执行的操作

- 未删除任何文件、分支或历史。
- 未 force push，未覆盖 `main`，未修改 GitHub 仓库设置。
- 未打标签、未创建新分支（等批准）。
