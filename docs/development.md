# HashOS 开发说明

## 环境要求

- Rust 固定版本：`1.101.0`（由根目录 `rust-toolchain.toml` 与 CI 共同锁定，含 rustfmt/clippy）。
- 构建 ISO / chroot / QEMU **一律在 GitHub Actions 中执行**，本地仅做源码编辑与轻量检查（fmt/clippy/test）。
- 基线：Debian 13 (trixie)，见 `docs/architecture/debian-build.md`。
- 分支规则见下文“分支与合并规则”。

## 常用命令

```bash
# 进入 Rust workspace
cd rust

cargo fmt --all -- --check     # 格式检查（CI 必过）
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace         # 单元测试
cargo build --workspace        # 本地编译验证（轻量允许）
```

## 目录速览

- `rust/` — Rust workspace（hash-theme 为首个 crate，其余组件按 Phase 逐个加入）
- `packages/` — DEB 打包骨架（开始 DEB 打包流水线时启用，对应 LEGACY-PHASE1-03）
- `config/` — live-build / apt / systemd 配置（Phase 1 后续任务）
- `build/` — 构建脚本（Phase 1 后续任务）
- 旧 Phase 1 构建任务编号为 `LEGACY-PHASE1-01` 至 `LEGACY-PHASE1-06`，见 `docs/architecture/phase1-plan.md`；当前 T1.x 编号以 T1 执行计划和对应报告为准。
- `docs/architecture/` — 架构文档（含运行模式、显示管理职责边界）
- `docs/requirements/` — 产品需求总表
- `docs/reports/` — 任务报告归档

## 分支与合并规则（GAP-7）

- `main`：稳定基线，受保护，只通过 PR 合入。
- `reboot/v1.0`：Phase 0 验收修订分支；后续每个任务从 `main` 切出 `feat/<task>`、`fix/<task>` 或 `docs/<task>` 分支。
- 每个 PR 必须写明：任务编号、变更内容、测试命令与实际结果。
- PR 必须通过 `ci.yml` 检查后才能合入；禁止强推、禁止删除 `main` 或改写历史。
- 过渡期：在 PR 流程与 CI 对 PR 的触发实际验证通过后，才启用 `main` 分支保护；不提前锁死开发流程。
- 当前仓库只有一名维护者时，PR 审批数设为 0，靠 CI 检查与 PR 记录约束；增加维护者后再要求至少 1 人审批。

## 纪律

遵循根目录 `AGENTS.md`：小步修改、真实测试、不虚报、每任务提交报告。
