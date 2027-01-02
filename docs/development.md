# HashOS 开发说明

## 环境要求

- Rust 固定版本：`1.101.0`（由根目录 `rust-toolchain.toml`、CI、Debian 13 验证脚本和 ISO 构建脚本共同锁定，均使用 rustup 安装，含 rustfmt/clippy）。
- Rust 最低支持版本（MSRV）：`1.86`，由 `rust/Cargo.toml` 的 `rust-version` 统一声明（`calloop 0.14.5` 与 `wayland-protocols 0.32.13` 要求 1.86+）。Debian 13 自带的 rustc 1.85.1 不能构建本 workspace，必须使用固定的 rustup 工具链。
- 构建 ISO / chroot / QEMU **一律在 GitHub Actions 中执行**，本地仅做源码编辑与轻量检查（fmt/clippy/test）。
- 基线：Debian 13 (trixie)，见 `docs/architecture/debian-build.md`。
- 分支规则见下文“分支与合并规则”。

## 常用命令

```bash
# 进入 Rust workspace
cd rust

cargo fmt --all -- --check     # 格式检查（CI 必过）
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace         # 单元测试 + 集成测试
cargo build --workspace        # 本地编译验证（轻量允许）

# 依赖与许可证检查（仓库根目录）
python3 scripts/check-licenses.py

# 性能基线（仓库根目录，Linux 可测全部指标）
bash scripts/bench-baseline.sh build-logs

# UI 原型构建与测量（iced / Slint / egui）
bash prototypes/bench.sh build-logs/prototypes

# Debian 13 环境验证（在 Debian 13 环境或 CI 中执行）
bash build/debian/verify-env.sh build-logs
```

工程规范见 [rust-guidelines.md](rust-guidelines.md)，测试规范见 [testing.md](testing.md)，CI 说明见 [ci.md](ci.md)，Debian 环境构建见 [build/debian/README.md](../build/debian/README.md)。

## 目录速览

- `rust/` — Rust workspace（`hash-core` 公共基础 crate、`hash-theme` 主题 crate；其余组件按 Phase 逐个加入）
- `prototypes/` — UI 技术路线原型（iced / Slint / egui），独立 workspace，不影响 `rust/` 主 workspace
- `scripts/` — 许可证检查与性能基线脚本
- `build/` — 构建脚本；`build/debian/` 为 Debian 13 基础环境验证流程
- `packages/` — DEB 打包骨架（开始 DEB 打包流水线时启用，对应 LEGACY-PHASE1-03）
- `config/` — live-build / apt / systemd 配置（Phase 1 后续任务）
- 旧 Phase 1 构建任务编号为 `LEGACY-PHASE1-01` 至 `LEGACY-PHASE1-06`，见 `docs/architecture/phase1-plan.md`；当前 T1.x 编号以 T1 执行计划和对应报告为准。
- `docs/architecture/` — 架构文档（含运行模式、显示管理职责边界）
- `docs/requirements/` — 产品需求总表
- `docs/reports/` — 任务报告归档

## 分支与合并规则（GAP-7）

- `main`：稳定基线，受保护，只通过 PR 合入。
- `reboot/v1.0`：Phase 0 验收修订分支；后续每个任务从 `main` 切出 `feat/<task>`、`fix/<task>` 或 `docs/<task>` 分支。
- 每个 PR 必须写明：任务编号、变更内容、测试命令与实际结果。
- 开发报告与测试结果使用 `docs/testing.md` 的统一报告格式；文档只写已实现和已验证的内容。
- PR 必须通过 `ci.yml` 检查后才能合入；禁止强推、禁止删除 `main` 或改写历史。
- 过渡期：在 PR 流程与 CI 对 PR 的触发实际验证通过后，才启用 `main` 分支保护；不提前锁死开发流程。
- 当前仓库只有一名维护者时，PR 审批数设为 0，靠 CI 检查与 PR 记录约束；增加维护者后再要求至少 1 人审批。

## 纪律

遵循根目录 `AGENTS.md`：小步修改、真实测试、不虚报、每任务提交报告。
