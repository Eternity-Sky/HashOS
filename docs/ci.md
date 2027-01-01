# HashOS CI 说明

CI 全部使用 GitHub Actions，不接触长期 GPG 签名私钥，不提交任何 secrets。所有工作流在 `pull_request`、`push` 到 `main` 和 `workflow_dispatch` 时触发。

## 工作流一览

| 文件 | 工作流 | 触发 | 内容 |
|---|---|---|---|
| `.github/workflows/ci.yml` | `ci` | PR / main / 手动 | `fmt / clippy / test`、依赖与许可证检查、性能基线 |
| `.github/workflows/debian-env.yml` | `debian13-env` | PR / main / 手动 | 在 `debian:trixie` 容器内执行 Debian 13 基础环境验证并归档日志/依赖清单/产物 |
| `.github/workflows/ui-prototypes.yml` | `ui-prototypes` | PR / main / 手动 | 安装 Linux 图形与字体依赖，检查原型 fmt/clippy，隔离 target 冷构建 iced/Slint/egui 原型并在 xvfb 下测量 |

`main` 分支保护当前要求的必需检查仍为 `fmt / clippy / test`（PR 必需，审批数 0）。其余工作流同样是合入前的质量门，但分支保护设置未改动。

## `ci` 工作流

1. `rust-checks`（`rust/`）：
   - `cargo fmt --all -- --check`
   - `cargo clippy --workspace --all-targets -- -D warnings`
   - `cargo test --workspace --lib --bins --locked`（单元测试）
   - `cargo test --workspace --tests --locked`（集成测试）
   - `cargo build --release --workspace --examples --locked`，上传 `examples/baseline` 产物
2. `license-check`：`python3 scripts/check-licenses.py`，读取 `rust/` 与 `prototypes/` 两个 workspace 的 `cargo metadata --locked`，解析 SPDX 风格 OR/AND/WITH 表达式校验所有第三方 crate；缺失或无可用允许许可会导致失败；原型 workspace 单独限定少量已记录例外（Slint GPL-3.0-only 选项、egui 默认字体 OFL/UFL）；上传 `license-report.md`。
3. `perf-baseline`：运行 `scripts/bench-baseline.sh build-logs`，在 job summary 输出表格，并上传性能报告与 release 产物归档。

## 失败定位

- 每个步骤独立命名（fmt / clippy / unit / integration / build / license / perf），失败时直接指出类别。
- 脚本输出写入 `build-logs/` 并作为 artifact 上传：`apt-update.log`、`apt-install.log`、`system-deps.log`、`packages.tsv`、`cargo-build.log`、`cargo-test.log`、`baseline.md`、`prototypes.md` 等。
- Debian 工作流日志中的 `[verify-env]` 前缀标记步骤；失败时 artifact 仍会由 `if: always()` 上传。

## 缓存

- Rust 工作流使用 `Swatinem/rust-cache@v2`，按 workspace 路径（`rust` 或 `prototypes`）分别缓存 registry 与 target。
- 不缓存 secrets，不缓存 GPG 材料。

## CI 限制（如实记录）

- `debian:trixie` 容器内没有 systemd PID 1；只验证 systemd/D-Bus 软件包可安装和版本可查，不验证服务启动。
- CI 运行在无 GPU 的虚拟机：UI 原型的 xvfb 冒烟只能证明窗口在软件/llvmpipe 环境下没有立即崩溃；无法代表真实 Wayland 会话、DPI 缩放或低端 GPU 表现。
- 不在 CI 中执行真实桌面会话、QEMU 启动或 ISO 构建（后续任务）。
