# HashOS 开发说明

## 环境要求

- Rust stable（版本由根目录 `rust-toolchain.toml` 锁定，含 rustfmt/clippy）
- 构建 ISO / chroot / QEMU **一律在 GitHub Actions 中执行**，本地仅做源码编辑与轻量检查（fmt/clippy/test/clippy）。
- 基线：Debian 13 (trixie)，见 `docs/architecture/debian-build.md`。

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
- `packages/` — DEB 打包骨架（T1.3 启用）
- `config/` — live-build / apt / systemd 配置（Phase 1 后续任务）
- `build/` — 构建脚本（Phase 1 后续任务）
- `docs/architecture/` — 架构文档（Phase 0 基线）
- `docs/reports/` — 任务报告归档

## 纪律

遵循根目录 `AGENTS.md`：小步修改、真实测试、不虚报、每任务提交报告。
