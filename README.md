# HashOS

基于 Debian 13 (trixie) Stable 的独立 Linux 桌面发行版：自主桌面 UI、自主系统交互、自主开发的核心应用、完整中文体验、Linux 软件兼容、极致轻量化，支持新旧 PC。

- 目标仓库：https://github.com/Eternity-Sky/HashOS
- 当前阶段：**T1 — 工程基础建设**（T1.2 已合入；T1.3 首个可启动 Debian 13 live ISO 已提交 PR #4，等待负责人验收）
- 开发分支：`main` 为稳定基线，新工作从 `reboot/v1.0` 或功能分支经 PR 合入
- 构建策略：**所有构建（含 ISO、chroot、QEMU 测试）尽可能在 GitHub Actions 中完成，不在本地构建**
- 许可证：[GPL-3.0-or-later](LICENSE)

## 关键决策

- 需求总表：[docs/requirements/requirements-master.md](docs/requirements/requirements-master.md)（v1.0 已批准）
- 重启与分支方案：[docs/architecture/restart-plan.md](docs/architecture/restart-plan.md)
- 运行模式：标准模式（完整视觉）与轻量模式（减少动画、阴影和非必要效果）共享同一套 HashTheme 设计语言，见 [ARCHITECTURE.md §11](docs/architecture/ARCHITECTURE.md)
- 显示管理：greetd 负责会话管理与 PAM 调用，HashLogin 作为 greetd 的图形 greeter，见 [ARCHITECTURE.md §12](docs/architecture/ARCHITECTURE.md)
- Rust 工具链固定为 `1.101.0`（`rust-toolchain.toml`、CI、Debian 13 与 ISO 构建均通过 rustup 使用同一版本）；workspace 最低支持版本（MSRV）为 `1.86`，由 `rust/Cargo.toml` 的 `rust-version` 统一声明
- 普通 CI 不接触长期 GPG 签名私钥；正式发布在隔离签名环境完成

## 文档索引

| 文档 | 内容 |
|---|---|
| [docs/architecture/ARCHITECTURE.md](docs/architecture/ARCHITECTURE.md) | HashOS Architecture Design（含运行模式、显示管理职责边界） |
| [docs/architecture/technical-selection.md](docs/architecture/technical-selection.md) | 完整技术选型清单（含待验证 UI 框架） |
| [docs/architecture/module-dependencies.md](docs/architecture/module-dependencies.md) | 模块依赖关系 |
| [docs/architecture/directory-design.md](docs/architecture/directory-design.md) | 项目目录设计 |
| [docs/architecture/repository-structure.md](docs/architecture/repository-structure.md) | 仓库结构审查与模块边界（T1.1） |
| [docs/architecture/debian-build.md](docs/architecture/debian-build.md) | Debian 基础构建方案（GitHub Actions） |
| [docs/architecture/hashwm-hashshell.md](docs/architecture/hashwm-hashshell.md) | HashWM 与 HashShell 架构 |
| [docs/architecture/localization.md](docs/architecture/localization.md) | 中文化方案 |
| [docs/architecture/compat-testing.md](docs/architecture/compat-testing.md) | 软件兼容性测试方案 |
| [docs/architecture/benchmarks.md](docs/architecture/benchmarks.md) | 性能基准测试方案 |
| [docs/architecture/phase1-plan.md](docs/architecture/phase1-plan.md) | Phase 1 详细开发计划（旧构建任务编号已重命名为 LEGACY-PHASE1-01..06） |
| [docs/requirements/requirements-master.md](docs/requirements/requirements-master.md) | 产品需求总表 v1.0 |
| [docs/development.md](docs/development.md) | 开发说明与分支规则 |
| [docs/rust-guidelines.md](docs/rust-guidelines.md) | Rust 工程规范（workspace、错误、日志、配置、路径、主题 API） |
| [docs/testing.md](docs/testing.md) | 测试说明、性能基线与统一报告格式 |
| [docs/ci.md](docs/ci.md) | GitHub Actions 工作流、缓存与限制 |
| [docs/reports/2027-01-01-T1.2.md](docs/reports/2027-01-01-T1.2.md) | T1.2 开发报告（工程基础、UI 原型实测、Debian 13 验证、CI） |
| [docs/reports/2027-01-01-T1.2-review.md](docs/reports/2027-01-01-T1.2-review.md) | T1.2 最终审查、修复记录与 T1.3 实施计划 |
| [docs/reports/2027-01-01-T1.3.md](docs/reports/2027-01-01-T1.3.md) | T1.3 开发报告（live ISO 构建、BIOS/UEFI QEMU 验证、指标与局限） |
| [build/debian/README.md](build/debian/README.md) | Debian 13 基础环境构建验证 |
| [build/iso/README.md](build/iso/README.md) | T1.3 Debian 13 live ISO 构建与 QEMU 启动验证 |
| [prototypes/README.md](prototypes/README.md) | UI 原型（iced / Slint / egui）与测量方法 |

## 开发纪律

遵循 `AGENTS.md`：小步修改、真实测试、不虚报进度、每完成一个独立任务提交 HashOS Development Report。
