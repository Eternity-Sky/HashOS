# HashOS UI 原型（iced / Slint / egui）

本目录是独立于 `rust/` workspace 的 Cargo workspace，包含三个可编译、可运行的桌面 UI 原型，用于验证 Rust UI 技术路线与 `hash-theme` 的衔接。原型只做最小界面（主题令牌映射 + 中文/英文字本样例），不代表最终 UI 框架选型已经锁定。

## 原型

| crate | 框架 | 主题接入方式 | 中文文本 |
|---|---|---|---|
| `proto-iced` | iced 0.13 | `iced::theme::Palette` 自定义主题 + 容器样式令牌 | 界面中显示中文样例；未在原型中加载 CJK 字体回退 |
| `proto-slint` | Slint 1.x（1.19.1） | `slint::Color` 与长度属性由 HashTheme 令牌赋值 | 依赖系统字体回退（Debian 安装 `fonts-noto-cjk`） |
| `proto-egui` | eframe/egui 0.29 | `egui::Visuals` 由 HashTheme 调色板映射 | 启动时尝试加载系统 CJK 字体（Noto CJK / 文泉驿 / Windows 微软雅黑），显示加载结果 |

每个原型支持 `--probe`：不打开窗口，只输出 HashTheme 映射结果（主题名、背景色、强调色、文字色、spacing.md），用于进程级基线测量。

## 构建与运行

```bash
cd prototypes
cargo build --release --workspace --locked
./target/release/proto-egui --probe
```

Linux 图形/字体依赖见 `.github/workflows/ui-prototypes.yml`。

## 测量

```bash
bash prototypes/bench.sh build-logs/prototypes
```

脚本输出 `prototypes.csv` 与 `prototypes.md`，记录：
- 构建时间（仅移除本 crate 二进制；依赖首次编译计入第一个 crate）
- release 二进制体积
- `cargo tree` 依赖条目数（按行去重）
- `--probe` 启动中位数（20 次）
- xvfb 下 GUI 冒烟（15 秒超时；exit 124 表示窗口持续存活）

## 未测量项（不得编造）

真实 GUI 会话启动延迟、GUI 空闲内存/CPU、Wayland 会话渲染、DPI 缩放、低端 GPU / 软件渲染、CJK 字形覆盖完整性。这些需要真实桌面会话或人工/VM 测试，CI 与当前开发环境无法完整测量。

## 测量结果与结论

CI Linux（ubuntu-latest，rustc 1.101.0，提交 `6b77217`，run `53131494967`）实测：

| 框架 | 构建 (s) | 二进制 (bytes) | 依赖条目 | --probe 中位数 (ms) | xvfb 冒烟 |
|---|---|---|---|---|---|
| iced | 47.34 | 7,855,536 | 339 | 4 | 窗口存活到 15s 超时 |
| Slint | 73.44 | 14,038,632 | 459 | 4 | 窗口存活到 15s 超时 |
| egui | 30.84 | 7,563,184 | 297 | 3 | 窗口存活到 15s 超时 |

本机 Windows（构建时间含首次依赖编译，仅供对照）：iced 181.4 s / 7,324,160 bytes；Slint 184.8 s / 9,701,376 bytes；egui 71.3 s / 3,896,320 bytes；xvfb 不可用（not_run）。

选型建议与限制见开发报告 `docs/reports/2027-01-01-T1.2.md` §4；CI artifact 为 `ui-prototypes-<sha>`。
