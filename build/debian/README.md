# Debian 13 环境构建验证

本目录提供可重复执行的 Debian 13 (Trixie) 基础环境验证流程。验证完整系统构建依赖（含 `libseat-dev`、`libpixman-1-dev`、`fonts-noto-cjk`、`fonts-dejavu-core`）、Rust 工具链、workspace 全部二进制编译与测试、中文字体检测和运行时动态库依赖。

## 文件

- `verify-env.sh`：在 Debian 13 环境中运行的验证脚本。
- `Dockerfile`：可选的本地容器环境定义（与 CI 使用同一脚本）。
- `../../.github/workflows/debian-env.yml`：CI 中在 `debian:trixie` 容器内执行该脚本，并归档日志、依赖清单与构建产物。

## 本地或 CI 运行

```bash
docker build -f build/debian/Dockerfile -t hashos-debian13 .
docker run --rm -v "$PWD":/src -w /src hashos-debian13 bash build/debian/verify-env.sh /src/build-logs
```

产物写入 `build-logs/`（不入库）：

- `debian-env.log`、`apt-update.log`、`apt-install.log`
- `system-deps.log`：rustc/cargo/systemd/dbus/wayland/xkbcommon/drm/gbm/input/libseat/pixman 版本与 CJK 字体匹配结果
- `packages.tsv`：已安装包的名称、版本、架构清单
- `cargo-build.log`、`cargo-test.log`、`cargo-examples.log`
- `ldd.log`：`hash-wm` / `hash-shell` / `hashos-test-client` 的动态库依赖检查（缺库即失败）
- 归档构建产物：`hash-theme`/`hash-core` 编译结果与 `baseline` 探针二进制

## 说明与限制

- `RUST_TOOLCHAIN` 默认 `1.101.0`，可通过 `HASH_RUST_TOOLCHAIN` 覆盖；脚本会校验实际 `rustc --version` 与固定版本一致，否则失败。

- 脚本强制检查 `/etc/os-release` 为 Debian 13 Trixie，否则失败。
- Debian 13 自带的 `cargo`/`rustc` 是发行版工具链（1.85.1），低于依赖要求的 Rust 1.86（`calloop 0.14.5`、`wayland-protocols 0.32.13`）。因此 `verify-env.sh` 通过 rustup 安装并使用固定的 `1.101.0` 工具链（与 `rust-toolchain.toml`、CI 和 ISO 构建一致），不再使用发行版 `cargo`/`rustc`。
- CI 容器没有 systemd PID 1；脚本只验证 systemd/D-Bus 软件包可安装、版本可查，不验证服务启动。真实 systemd 会话验证属于后续 live/VM 阶段，未在本轮实测。
- live-build 接入方式：`verify-env.sh` 的包清单 `BASE_PACKAGES` 与日志/清单格式可直接作为后续 live-build 的 `package-lists/` 与 hook 输入；本轮不生成 ISO，仅准备可重复的环境构建脚本。
