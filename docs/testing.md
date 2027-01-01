# HashOS 测试说明

## 测试分层

| 层级 | 位置 | 命令 | 说明 |
|---|---|---|---|
| 单元测试 | 各 crate `src/**` 内 `#[cfg(test)] mod tests` | `cargo test --workspace --lib --bins --locked` | 纯逻辑、不触碰外部系统状态 |
| 集成测试 | `rust/hash-core/tests/*.rs` | `cargo test --workspace --tests --locked` | 真实文件系统读写（临时目录，用后清理） |
| 文档测试 | crate 文档注释 | `cargo test --doc --workspace --locked` | 当前无文档示例，占位为 0 |
| 原型编译与测量 | `prototypes/`（独立 workspace） | `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`bash prototypes/bench.sh` | iced / Slint / egui 三套 UI 原型的格式、clippy、隔离 target 冷构建、体积、探针启动、xvfb 冒烟 |
| Debian 13 环境验证 | `build/debian/verify-env.sh` | CI `debian13-env` 工作流 | 在 `debian:trixie` 容器内安装依赖并编译测试 workspace |

## 单元测试规范

- 测试名描述行为（如 `missing_file_is_config_not_found`），不依赖执行顺序。
- 不修改进程级全局环境变量；需要环境输入的路径逻辑用闭包注入（参考 `hash_core::paths::*_with`）。
- 测试代码同样要过 `cargo fmt` 与 `cargo clippy --all-targets -- -D warnings`。
- 临时文件写到系统临时目录并在测试结束时删除，禁止在仓库内产生测试残留。

## 集成测试规范

- 放在 `rust/<crate>/tests/<topic>.rs`，只使用 crate 的公开 API。
- 每个测试使用独立临时目录，避免并发冲突。

## 当前基线（实测）

- 本机 Windows + CI `debian:trixie`（rustc/cargo 1.85.1）：`cargo test --workspace --locked` 为 35 passed / 0 failed（`hash-core` 单元 14 + 集成 4，`hash-theme` 单元 17；T1.2 审查修复后）。
- CI ubuntu-latest（1.101.0）基线：干净 release 构建 10.54 s，探针 529 KiB，启动中位数 3 ms，峰值 RSS 2,292 KiB，workspace 2 / 第三方 20（`ci` run `53131494971`，sha `6b77217`）。
- 详细数据与限制见 `docs/reports/2027-01-01-T1.2.md`。

## 性能基线测量

- `scripts/bench-baseline.sh [OUT_DIR]` 测量：干净 release 构建时间、探针二进制体积、探针启动时间（20 次，min/median/mean/max）、峰值 RSS（Linux `/usr/bin/time -v`）、workspace crate 数、第三方 crate 数，并归档探针二进制。
- `prototypes/bench.sh [OUT_DIR]` 测量：三个 UI 原型的构建时间、二进制体积、依赖条目数（`cargo tree` 去重行数）、`--probe` 启动中位数、xvfb GUI 冒烟结果。
- 未实测项目必须在报告中明确写“未实测”，不得编造：真实 GUI 会话启动延迟、GUI 空闲内存/CPU、Wayland 会话渲染、DPI 缩放、低端 GPU/软件渲染、CJK 字形覆盖。

## 统一测试报告格式

所有 HashOS 测试/性能报告使用以下字段（Markdown 表格或列表均可）：

```text
报告名称：
日期（UTC）：
提交 SHA：
环境：OS / 内核 / 工具链 / 硬件要点
检查项：
  - <命令或脚本> | 结果（passed/failed/skipped） | 关键输出
性能指标：
  - 指标名 | 数值 | 单位 | 测量方法 | 是否实测（实测/未实测）
限制与未覆盖项：
```

CI 产物命名：`debian13-env-<sha>`、`debian13-rust-artifacts-<sha>`、`ui-prototypes-<sha>`、`perf-baseline-<sha>`、`license-report-<sha>`、`hash-baseline-<sha>`。
