# HashOS Phase 1 详细开发计划：Build Infrastructure

> **编号说明（FIX-T1.1-01）：** 本文原任务编号 T1.1–T1.6 代表旧构建基础设施任务，与当前 T1 阶段编号冲突，已统一重命名为 `LEGACY-PHASE1-01` 至 `LEGACY-PHASE1-06`。原有任务内容完整保留。当前仓库的 T1.1、T1.2 等编号以新的 T1 执行计划（工程基础建设）及其报告为准，不得混用。

前置：Phase 0 架构批准。目标：建立完整 CI 构建链——代码检查 → DEB → APT 仓库 → Live ISO → QEMU 冒烟。Phase 1 完成标志：CI 可一键产出可启动的 HashOS Live ISO（内容可暂为 Debian base + 占位 shell），且所有构建在 GitHub Actions 中完成。

## 1. 任务分解

### LEGACY-PHASE1-01 仓库脚手架（本地可做）

- 建立 `rust/` cargo workspace、`packages/*/debian/` 打包骨架、`config/`、`build/`、`tests/` 目录（见 directory-design.md）。
- 引入 CI 最小集：`ci.yml` 跑 `cargo fmt --check`、`clippy -D warnings`、`cargo test --workspace`。
- 验收：push 后 CI 绿色；workspace 内有一个最小 crate（如 `hash-theme` 骨架）可编译测试。

### LEGACY-PHASE1-02 Rust 工具链与依赖基线

- `rust-toolchain.toml` 锁 stable；workspace 统一依赖版本。
- 引入 smithay、wayland-client/server、winit（后端）、iced 或 slint（先以 hash-theme 无关的 hello-world 验证）。
- 验收：headless 测试在 CI Ubuntu runner 通过；记录依赖清单入库。

### LEGACY-PHASE1-03 DEB 打包流水线

- 选定打包方式：`dh-cargo`（debian/ 标准）或 `cargo-deb`；推荐 dh-cargo 以兼容 Debian 工具链。
- `packages.yml`：构建 workspace → 每 crate 生成 `.deb` → `dpkg-deb`/`apt-ftparchive` 生成 `dists/stable/main/binary-amd64/` 仓库 → artifact。普通 CI 不接触 GPG 私钥；开发阶段产物不签名，正式发布签名在隔离签名环境完成（见 debian-build.md §3）。
- 验收：artifact 中含 ≥1 个自有包（hash-theme）+ 可 `apt install` 的仓库结构；CI 日志完整。

### LEGACY-PHASE1-04 Live ISO 构建

- 选型决策点：live-build（首选）vs mkosi。建议先用 live-build。
- `config/live-build/`：auto/config、package-lists（base + wayland + pipewire + NM + 中文语言环境 + hashos-meta）、includes.chroot（sources.list、systemd unit 占位、motd）、hooks。
- `iso.yml`：拉起 packages artifact → live-build 构建 → ISO + sha256 → artifact。
- 验收：产出 hybrid ISO；`xorriso`/`isoinfo` 校验引导目录存在。

### LEGACY-PHASE1-05 QEMU 冒烟测试

- `qemu-test.yml`：下载 ISO → QEMU 启动（OVMF/BIOS 自动选择）→ expect 脚本等待到 login/prompt → 执行基础命令（uname、apt update 连通性、systemctl 状态）→ 收集 serial 日志与截图 → artifact。
- 验收：CI 日志证明 ISO 可启动到 shell/安装界面；失败时保存日志便于调试。

### LEGACY-PHASE1-06 HashOS 最小会话（可选并入 LEGACY-PHASE1-05 验收）

- 若 Phase 1 内 hash-wm 未就绪，ISO 可先自动登录到 TTY 或极简 winit demo；Phase 2 再上真桌面。
- 验收：ISO 首次启动不落安装程序、不报错进入可用状态。

## 2. 里程碑与顺序

```
M1 (LEGACY-PHASE1-01 + LEGACY-PHASE1-02)  CI 绿 + workspace 可编译        ~第1周
M2 (LEGACY-PHASE1-03)                     DEB + APT 仓库 artifact          ~第1-2周
M3 (LEGACY-PHASE1-04)                     ISO 构建 artifact                ~第2-3周
M4 (LEGACY-PHASE1-05)                     QEMU 冒烟通过                    ~第3周
```

（时间为粗估，仅排序参考；实际以进度报告为准。）

## 3. 风险与对策

| 风险 | 对策 |
|---|---|
| GitHub Actions 时长/额度 | ISO 构建仅 tag/手动触发；启用缓存；评估自托管 runner |
| live-build 包源不稳定 | 锁定 Debian point release；失败重试；备选快照源 |
| dh-cargo 与 Rust edition 兼容 | LEGACY-PHASE1-02 先做 hello-world DEB 验证 |
| QEMU 无 KVM（runner） | 用 TCG 模式，接受变慢；仅冒烟不跑性能 |
| GPG 签名密钥管理 | 普通 CI 不接触长期签名私钥；正式发布签名在隔离签名环境（独立设备/受保护环境）离线完成，公钥入库 config/apt；开发阶段产物不签名 |

## 4. Phase 1 验收标准（Definition of Done）

1. `ci.yml`/`packages.yml`/`iso.yml`/`qemu-test.yml` 四个 workflow 在仓库中并可手动/按规则触发。
2. 一条命令路径（tag 或 workflow_dispatch）产出：ISO artifact + sha256 + APT 仓库 artifact。
3. QEMU 冒烟 job 绿，日志证明 ISO 引导成功。
4. `docs/reports/` 有每个任务的 HashOS Development Report。
5. 无本地构建依赖：README/AGENTS 已声明构建一律 CI。

## 5. 需要负责人批准的事项

- live-build vs mkosi 最终选型（建议 live-build 先行）。
- GUI 框架原型（iced vs slint）可推迟到 Phase 3，但 Phase 1 需保留 Cargo 依赖验证。
- Actions 额度策略：是否允许定时全量 ISO 构建。
