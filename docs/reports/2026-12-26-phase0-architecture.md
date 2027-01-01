# HashOS Development Report — Phase 0 Architecture

> 编号说明（FIX-T1.1-01）：本文中的旧 Phase 1 任务编号 T1.1–T1.6 已统一重命名为 LEGACY-PHASE1-01 至 LEGACY-PHASE1-06（见 `docs/architecture/phase1-plan.md`），与当前 T1 阶段编号无关。

**1. 当前阶段**

- Phase：0 — Architecture
- Task：输出 Architecture Design v1.0 全套文档
- 状态：已完成，等待负责人批准

**2. 完成内容**

- 完成 HashOS Architecture Design v1.0 及其 9 个支撑文档：技术选型、模块依赖、目录设计、Debian 构建方案（全部走 GitHub Actions）、HashWM/HashShell 架构、中文化方案、兼容性测试方案、性能基准方案、Phase 1 计划。
- 明确自主边界：底层复用 Debian Stable（内核/systemd/APT/glibc），自主代码集中于桌面壳层、核心应用、主题、安装器、中文化。
- 明确构建纪律：本地不构建，ISO/chroot/QEMU 全部 GitHub Actions。

**3. 文件变更**

新增：

- `README.md` — 项目入口与文档索引
- `AGENTS.md` — 开发纪律（汇报制度、真实性、CI 构建策略）
- `docs/architecture/ARCHITECTURE.md` — 总体架构 v1.0
- `docs/architecture/technical-selection.md` — 技术选型清单
- `docs/architecture/module-dependencies.md` — 模块依赖关系
- `docs/architecture/directory-design.md` — 项目目录设计
- `docs/architecture/debian-build.md` — Debian 基础构建方案
- `docs/architecture/hashwm-hashshell.md` — HashWM 与 HashShell 架构
- `docs/architecture/localization.md` — 中文化方案
- `docs/architecture/compat-testing.md` — 兼容性测试方案
- `docs/architecture/benchmarks.md` — 性能基准方案
- `docs/architecture/phase1-plan.md` — Phase 1 详细计划
- `docs/reports/2026-12-26-phase0-architecture.md` — 本报告

修改/删除：无（仓库初始为空）。

**4. 技术实现**

- 架构决策：Wayland + Smithay（Rust compositor）+ layer-shell HashShell；APT/Flatpak/AppImage/Wine 分层兼容；ext4 默认 + btrfs 可选；live-build 为主构建方案。
- 新增依赖：无（纯文档阶段）。
- 架构变化：确立"复用 Debian 基础、自主桌面层"的边界，拒绝 fork 现有桌面环境。

**5. 测试记录**

- 构建：不适用（文档阶段，无代码）。
- 测试：文档完整性自查——10 项要求交付物全部覆盖（ARCHITECTURE.md §1-10 与各专项文档一一对应）。
- 通过：10/10 交付物齐备；失败：0；未覆盖：无（Phase 0 范围内）。

**6. 当前问题**

- HashLogin 方案（greetd vs 自研）留待 Phase 3 原型评估。
- HashShell UI 框架（iced/slint/自研）留待 Phase 3 评估，已列入风险。
- live-build vs mkosi 未最终定稿（建议 live-build 先行）。
- GitHub Actions 额度对大 ISO 构建的影响待实际验证。
- 无硬件环境，性能目标为草案值。

**7. 下一步**

- 下一任务：Phase 1 T1.1 仓库脚手架 + CI 最小集（待批准后执行）。
- 预计修改范围：创建 `rust/` workspace、`packages/`、`config/`、`build/` 目录骨架与 `ci.yml`。
- 验收标准：CI 绿、workspace 可编译、报告归档。

**8. 负责人决策**

需要批准：

1. 本架构 v1.0 是否定稿进入 Phase 1。
2. live-build 为主的构建路线确认。
3. 是否允许 Phase 1 开始执行 T1.1。
4. 性能目标草案值（ISO ≤3.5GB、空闲内存 ≤1GiB、冷启动 ≤25s）是否认可为正式目标。
