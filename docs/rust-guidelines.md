# HashOS Rust 工程规范

适用范围：`rust/` workspace（`hash-core`、`hash-theme` 及后续 Hash 组件）。本规范只记录已经落地的做法，不预先规定未实现组件的具体实现。

## Workspace 与依赖管理

- 单一 workspace：`rust/Cargo.toml`，`resolver = "2"`。
- 公共元数据（`version`、`edition`、`license`、`repository`）在 `[workspace.package]` 统一定义，crate 用 `workspace = true` 继承。
- 依赖版本在 `[workspace.dependencies]` 统一管理，crate 只引用 workspace 版本，禁止各 crate 自行固定不同版本。
- 当前直接依赖：`serde`（derive）、`thiserror`、`toml`、`log`。保持低依赖；确需新增依赖时先检查许可证（见 `scripts/check-licenses.py`）与体积影响，禁止为目录好看创建空 crate。
- 工具链固定：`rust-toolchain.toml` = `1.101.0`（含 rustfmt/clippy）。CI、`build/debian/verify-env.sh` 和 `build/iso/build-iso.sh` 都通过 rustup 安装并使用这个固定版本；Debian 13 自带的 rustc 1.85 无法满足依赖的 1.86 要求。
- 最低支持工具链（MSRV）：`1.86`，统一声明在 `rust/Cargo.toml` 的 `[workspace.package] rust-version`，各 crate 通过 `rust-version.workspace = true` 继承。依赖升级不得在未评估的情况下突破该版本；`calloop 0.14.5` 与 `wayland-protocols 0.32.13` 是当前的下限来源。
- Release profile 启用 `opt-level = "s"`、`lto = true`、`codegen-units = 1`、`strip = true`，服务轻量化目标。

## 错误处理

- 公共错误类型在 `hash-core::error::Error`（基于 `thiserror`），统一返回 `hash_core::Result<T>`。
- 错误消息必须能安全写入日志，不得包含密码、令牌等敏感数据。
- 组件如需领域错误，可在自身 crate 定义独立错误枚举（例如 `hash_theme::ThemeError`），不要把所有业务塞进 `hash-core`。

## 日志

- 使用 `log` 宏（`error!`/`warn!`/`info!`/`debug!`/`trace!`），程序入口调用一次 `hash_core::logging::init()`。
- 日志级别由环境变量 `HASH_LOG` 控制（`error|warn|info|debug|trace|off`，默认 `info`），未识别值回退 `info`。
- 当前实现为极简 stderr 输出（`[LEVEL] target: message`），不引入 `env_logger` 等额外依赖；若已有其他 logger，`init()` 不修改其全局级别。

## 配置读取

- 配置使用 TOML，存于 `$XDG_CONFIG_HOME/hashos/`（见 `hash_core::paths`）。
- 统一通过 `hash_core::config::{load, save, from_str, to_string}` 读写：UTF-8、pretty 输出、保存时自动创建父目录、先写同目录临时文件再重命名（原子替换，避免中断产生截断文件）、缺失文件返回 `Error::ConfigNotFound`。
- 各应用定义自己的 `serde::Deserialize + Serialize` 配置结构，不共享一个巨大的全局配置结构。

## 路径处理

- 使用 `hash_core::paths` 的 XDG 辅助函数（`config_dir`、`data_dir`、`cache_dir`、`user_themes_dir`、`system_themes_dir`）。
- 纯函数以环境变量查询闭包为参数（`*_with`），便于无全局状态测试；业务代码不得自行硬编码 `~/.config`。

## 版本信息

- 使用 `hash_core::version::VersionInfo::current()` 输出名称、版本、目标 OS/架构；`Display` 格式为 `name version (os-arch)`。

## HashTheme（主题公共 API）

- `hash-theme` 是主题公共 API、设计令牌与数据模型（不是 Wayland 协议）。
- 内置主题以 TOML 文件存放在 `rust/hash-theme/themes/`，编译期嵌入（`include_str!`）：`hash-dark`、`hash-light`。
- 加载入口：`dark_theme()`、`light_theme()`、`builtin_themes()`、`theme_by_name()`、`from_toml_str()`、`load_theme()`、`load_theme_dir()`、`save_theme()`。
- 令牌校验：`Theme::validate()` 检查主题名非空、间距为 4pt 网格、动效时长 `fast < normal < slow`；所有主题结构拒绝未知字段（`deny_unknown_fields`），避免拼写错误被静默忽略；`save_theme()` 使用临时文件 + 重命名原子写入。
- UI 组件只通过该 crate 的公开类型读取令牌，不直接解析主题文件。

## 模块与接口约定

- 保持低耦合：`hash-core` 不依赖任何 GUI/异步运行时；`hash-theme` 不依赖 `hash-core`。
- 为后续 HashWM/HashShell/HashFiles 预留的是 crate 边界与公开 API 约定，不提前实现没有需求的业务功能。

## 检查命令（提交前必过）

```bash
cd rust
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

UI 原型位于 `prototypes/`，是独立 workspace，不进入 `rust/` 主 workspace；其构建与测量见 `docs/testing.md` 与 `.github/workflows/ui-prototypes.yml`。
