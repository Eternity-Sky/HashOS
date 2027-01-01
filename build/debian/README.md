# Debian 13 环境构建验证

本目录提供可重复执行的 Debian 13 (Trixie) 基础环境验证流程。本轮目标是验证基础依赖、Rust 工具链与 `hash-theme` / `hash-core` 编译测试，不生成最终桌面 ISO。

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
- `system-deps.log`：rustc/cargo/systemd/dbus/wayland/xkbcommon/drm/gbm/input 版本
- `packages.tsv`：已安装包的名称、版本、架构清单
- `cargo-build.log`、`cargo-test.log`
- 归档构建产物：`hash-theme`/`hash-core` 编译结果与 `baseline` 探针二进制

## 说明与限制

- 脚本强制检查 `/etc/os-release` 为 Debian 13 Trixie，否则失败。
- Debian 的 `cargo` 是发行版工具链（不是 rustup 1.101.0）；`rust-toolchain.toml` 只影响 rustup，因此脚本用发行版 `cargo`/`rustc` 验证可编译性，CI 主工作流仍用固定版本 1.101.0。
- CI 容器没有 systemd PID 1；脚本只验证 systemd/D-Bus 软件包可安装、版本可查，不验证服务启动。真实 systemd 会话验证属于后续 live/VM 阶段，未在本轮实测。
- live-build 接入方式：`verify-env.sh` 的包清单 `BASE_PACKAGES` 与日志/清单格式可直接作为后续 live-build 的 `package-lists/` 与 hook 输入；本轮不生成 ISO，仅准备可重复的环境构建脚本。
