# Debian 基础构建方案 v1.0

约束：**所有构建在 GitHub Actions 中执行**，不在本地构建 ISO / chroot / QEMU 镜像。

## 0. Debian 基线（负责人批准，2026-12-26）

- 基线发行版：**Debian 13 (trixie)**，构建时记录具体 point release 与软件包版本。
- 不直接依赖不受控制的 `latest`；仓库配置使用 stable/trixie 并在 manifest 中记录实际解析版本。
- 升级 Debian Stable 基线必须单独评估并记录，不自动跟随。
- Phase 1 不建自有服务器；APT 仓库仅生成元数据与构建产物作为 Actions artifact 保存。

## 1. 构建路线选型

| 方案 | 说明 | 选型 |
|---|---|---|
| Debian live-build | 官方 live ISO 工具链，成熟，产出 hybrid ISO | **首选**（Phase 1 落地） |
| mkosi | systemd 系现代镜像构建，可产 ISO/raw/qcow2 | 备选/补充，用于安装介质与测试镜像 |
| 自研 debootstrap 脚本 | 灵活但工作量大 | 仅用于最小 rootfs 实验 |

Phase 1 决策点：live-build 为主；若 live-build 对自定义包源/启动流程限制过大，切 mkosi。两者都在 CI 中运行。

## 2. 构建流水线（GitHub Actions）

```
┌────────────┐   ┌──────────────┐   ┌────────────┐   ┌─────────────┐
│ ci.yml     │──▶│ packages.yml │──▶│ iso.yml    │──▶│ qemu-test.yml│
│ fmt/clippy │   │ Rust→DEB     │   │ live-build │   │ QEMU 启动    │
│ + 单测     │   │ + APT repo   │   │ → ISO      │   │ 冒烟/兼容/基准│
└────────────┘   └──────────────┘   └────────────┘   └─────────────┘
     │                                   │                  │
     └──── artifacts: 日志/报告 ◀─────────┴──────────────────┘
```

- `ci.yml`：每次 push/PR 运行 `cargo fmt --check`、`cargo clippy`、`cargo test`（workspace 级，Linux runner）。
- `packages.yml`：workspace 构建 → `dh-cargo`/`cargo-deb` 或手写 debian/ 规则 → `.deb` → 生成 `dists/` APT 仓库 → 上传 artifact。
- `iso.yml`：检出 + 下载 packages artifact（或同 job 内构建）→ live-build `--archives`/`--packages` 注入自有仓库 → 产出 `hashos-*.iso` → artifact（ISO 可能较大，注意 Actions 存储限制；长期可用 Release 存正式版）。
- `qemu-test.yml`：下载 ISO → QEMU/KVM 启动 → expect/ssh 自动化验证 → 收集日志与截图 → artifact。

## 3. 自有 APT 仓库

- 仓库布局：`dists/stable/main/binary-amd64/Packages.gz` + `Release` + `InRelease`（GPG 签名）。
- 签名策略（负责人批准）：普通 CI 不接触长期 GPG 签名私钥，也不把私钥存入 GitHub Secrets 供普通构建使用。开发阶段 CI 只产出未签名的仓库结构；正式发布时在隔离签名环境（独立设备或受保护环境）离线签名 `Release`/`InRelease`，公钥入库 `config/apt/` 并随 ISO 内置 `/etc/apt/trusted.gpg.d/hashos.asc`。
- `sources.list` 模板在 `config/apt/`，HashWelcome 首启可切换镜像。
- HashOS 应用更新走此仓库；不建自有包格式。

## 4. Live 镜像内容

- live-build `package-lists`：base 系统 + Xorg/Wayland 依赖 + PipeWire/NM + 自有包全家桶 + 中文语言包。
- `includes.chroot/`：自定义 systemd unit、NetworkManager 配置、默认源、motd、Plymouth。
- `hooks/`：live 用户自动登录到 HashWM 的会话（或显示安装界面）。
- `binary/`：squashfs 压缩、hybrid ISO、引导（GRUB + syslinux 兼容视需要）。

## 5. 安装路径

- Live 环境中 HashInstaller 运行 → 检测目标盘 → 分区（parted）→ mkfs（ext4 默认 / btrfs 可选）→ debootstrap 或 rsync rootfs → chroot 内安装内核/引导/grub → 重启。
- 与 live-build 解耦：Installer 操作"已构建好的 rootfs 镜像/或 debootstrap 源"，具体在 Phase 8 细化。

## 6. 缓存与加速

- cargo registry / target 缓存（`Swatinem/rust-cache` 或 actions/cache）。
- apt 缓存挂载减少 Debian 镜像下载（注意镜像源稳定性，失败重试）。
- ISO 构建按需触发（tag/手动），不每次 push 全量构建；PR 只跑 ci + packages。

## 7. 产物与版本

- 版本号：`YYYY.M.D` 或 semver 由 tag 决定；构建 manifest 记录 commit SHA、包版本、ISO sha256。
- 测试报告随 qemu-test artifact 归档至 `docs/`（手动或自动 PR 回写摘要，不回写二进制）。

## 8. 风险

- GitHub Actions 免费额度对大 ISO 构建可能不足 → 备选：自托管 runner / 按需触发 / Release 资产分发。
- live-build 构建时间长 → 缓存 + 分层（base rootfs artifact 复用）。
- arm64 构建需对应 runner/镜像，Phase 9 再议。

## 9. T1.2 已落地的 Debian 13 环境验证

- `build/debian/verify-env.sh`：在 Debian 13 (trixie) 环境中强制校验 `/etc/os-release`，安装基础依赖（构建工具、systemd、dbus、wayland/xkbcommon/libinput/drm/gbm、EGL/GLES、PipeWire、NetworkManager、Xwayland、fontconfig、Noto CJK、mesa-utils），通过 rustup 安装固定工具链 `1.101.0`（Debian 13 自带的 rustc 1.85 不能满足依赖要求的 1.86+），记录 rustc/cargo/systemd/dbus/wayland 等版本与 `dpkg-query` 完整包清单，然后在 `rust/` 执行 `cargo build --workspace --examples --locked` 与 `cargo test --workspace --locked`。
- `.github/workflows/debian-env.yml`：在 `debian:trixie` 容器内运行上述脚本，归档日志、`packages.tsv`、编译/测试日志与 Rust 产物。
- `build/debian/Dockerfile`：本机可选复现用最小镜像定义。
- live-build 接入方式：`verify-env.sh` 的包集合与包清单格式可作为后续 live-build `package-lists` 的输入；本轮未生成 ISO，未验证 systemd 服务启动（容器无 PID 1）。真实构建结果以 `debian13-env` 工作流日志为准。
- T1.4 起工具链统一：`rust-toolchain.toml`、`.github/workflows/ci.yml`、`build/debian/verify-env.sh`、`build/iso/build-iso.sh` 全部使用 rustup 固定的 `1.101.0`；workspace MSRV 统一在 `rust/Cargo.toml` 声明为 `1.86`。

## 10. T1.3 已落地的首个 live ISO 流水线

- 配置：`config/live-build/auto/config`（live-build 20250505+deb13u1，发行版 trixie，amd64，iso-hybrid，syslinux + grub-efi，xz 压缩，卷标 HASHOS），显式包列表 `config/live-build/package-lists/hashos-desktop.list.chroot`，chroot hook `0100-hashos-config.chroot`，以及 `includes.chroot/` 中的 greetd 配置、`hashos-runtime-dirs.service`（在 `live-config` 创建 `hashos` 用户后、`greetd` 启动前，以 root 创建 `/run/hashos` 与 `/var/log/hashos`，属主 `hashos:hashos`，权限 0755）、官方 HashWM + HashShell 会话（`hashos-session`）、调试用 cage + foot 回退会话（`hashos-debug-session`）、`hashos-verify` 探针和 systemd 单元。
- 构建：`build/iso/build-iso.sh` 在特权 `debian:trixie` 容器内执行；注意 live-build 从项目根目录读取 `auto/config`（构建脚本已按此布局安装）。
- 验证：`build/iso/qemu-test.sh` 以 QEMU TCG（q35，2 GB 内存，2 vCPU）分别 BIOS 与 UEFI（OVMF）启动，等待串口 `HASHOS_VERIFY_OK`，默认 300 秒超时；失败时输出诊断和串口尾部。
- CI：`.github/workflows/iso.yml`，artifact 为 `hashos-iso-<sha>` 与 `qemu-test-<sha>`。
- 实测（run `53152517706`，2027-01-01）：ISO 526385152 字节，SHA256 `1fc5e34eeb9a05846b8eb8498bf4ecc25c02f7eb766760a892dd0a5dc0ac7317`，构建 239 秒，398 个包；BIOS 75 秒、UEFI 78 秒完成全部 16 项检查。详见 `docs/reports/2027-01-01-T1.3.md`。
- 当前 ISO 中仅含占位会话，HashWM/HashShell/安装器尚未实现。
