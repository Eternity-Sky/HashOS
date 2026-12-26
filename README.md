# HashOS

基于 Debian 的独立 Linux 桌面发行版：自主桌面 UI、自主系统交互、自主开发的核心应用、完整中文体验、Linux 软件兼容、极致轻量化，支持新旧 PC。

- 目标仓库：https://github.com/Eternity-Sky/HashOS
- 当前阶段：**Phase 0 — Architecture**（设计定稿，等待负责人批准）
- 构建策略：**所有构建（含 ISO、chroot、QEMU 测试）尽可能在 GitHub Actions 中完成，不在本地构建**。

## 文档索引

| 文档 | 内容 |
|---|---|
| [docs/architecture/ARCHITECTURE.md](docs/architecture/ARCHITECTURE.md) | HashOS Architecture Design v1.0 总览 |
| [docs/architecture/technical-selection.md](docs/architecture/technical-selection.md) | 完整技术选型清单 |
| [docs/architecture/module-dependencies.md](docs/architecture/module-dependencies.md) | 模块依赖关系 |
| [docs/architecture/directory-design.md](docs/architecture/directory-design.md) | 项目目录设计 |
| [docs/architecture/debian-build.md](docs/architecture/debian-build.md) | Debian 基础构建方案（GitHub Actions） |
| [docs/architecture/hashwm-hashshell.md](docs/architecture/hashwm-hashshell.md) | HashWM 与 HashShell 架构 |
| [docs/architecture/localization.md](docs/architecture/localization.md) | 中文化方案 |
| [docs/architecture/compat-testing.md](docs/architecture/compat-testing.md) | 软件兼容性测试方案 |
| [docs/architecture/benchmarks.md](docs/architecture/benchmarks.md) | 性能基准测试方案 |
| [docs/architecture/phase1-plan.md](docs/architecture/phase1-plan.md) | Phase 1 详细开发计划 |

## 开发纪律

遵循 `AGENTS.md`：小步修改、真实测试、不虚报进度、每完成一个独立任务提交 HashOS Development Report。
