# HashOS Architecture Design v1.0

状态：Phase 0 定稿候选，待项目负责人批准。

## 1. 定位

HashOS 是基于 Debian 的独立 Linux 桌面发行版。价值主张：

1. 自主设计的桌面 UI。
2. 自主设计的系统交互。
3. 自主开发的桌面应用。
4. 完整的中文及国内使用体验。
5. 尽可能兼容现有 Linux 软件。
6. 极致轻量化。
7. 支持新旧 PC。

HashOS 不重新发明 Linux 基础设施。自主开发的目标是桌面与体验层，不是替换 APT/dpkg/systemd/内核。

## 2. 总体分层

```
┌─────────────────────────────────────────────┐
│ HashShell（面板 / 概览 / 通知 / 锁屏 / 菜单）  │
├─────────────────────────────────────────────┤
│ HashDesktop（桌面图标 / 小组件 / 壁纸）        │
├─────────────────────────────────────────────┤
│ HashWM（Wayland compositor，Smithay）       │
│   + HashTheme（设计令牌 / 主题引擎）          │
├─────────────────────────────────────────────┤
│ 会话基础设施层                                 │
│   D-Bus · PipeWire · NetworkManager · Mesa   │
│   udev · Flatpak · AppImage · XWayland       │
├─────────────────────────────────────────────┤
│ Debian Stable 基础系统                         │
│   glibc · systemd · APT/dpkg · 内核 · util    │
└─────────────────────────────────────────────┘
```

- 底层一律复用 Debian Stable 上游组件，不 fork、不魔改内核。
- 自主代码集中在中上层：桌面环境、核心应用、主题、安装器、中文化配置。
- 所有自主组件以 Rust 为主（系统/图形核心），C 仅用于必要底层接口，TypeScript 仅用于独立 UI 模块，Python 用于构建/自动化，Shell 用于系统集成脚本。

## 3. 图形栈

- Wayland 为主显示协议。
- **Smithay**（Rust Wayland compositor 库）作为 HashWM 的 compositor 核心。
- **XWayland** 提供 X11 应用兼容层，默认启用，用户可关闭。
- Mesa 提供 OpenGL/Vulkan 驱动，llvmpipe 软件渲染保证无 GPU 机器可用。
- PipeWire 统一音频/视频。
- udev + logind 处理设备与会话。

HashWM 不是 GNOME/KDE 的 fork，是独立 Smithay compositor；不允许"改主题后称为自主桌面"。

## 4. 桌面应用清单

| 组件 | 职责 | 语言 |
|---|---|---|
| HashShell | 面板、通知中心、概览、应用菜单、锁屏、OSD | Rust +（可选 TS 前端模块） |
| HashFiles | 文件管理器 | Rust |
| HashSettings | 系统设置 | Rust |
| HashStore | 应用商店（DEB/Flatpak/AppImage 聚合） | Rust |
| HashTerminal | 终端 | Rust |
| HashLogin | 登录界面（ greetd 后端或自研） | Rust |
| HashWelcome | 首次启动向导（语言/网络/镜像源/用户） | Rust |
| HashDesktop | 桌面图标与小组件层 | Rust |
| HashTheme | 设计令牌、主题文件格式、运行时切换 | Rust（核心）+ 数据文件 |
| HashInstaller | 安装程序（Live 环境下运行） | Rust |
| HashUpdate | 系统更新前端 | Rust |

所有应用共享 HashTheme 的设计令牌，禁止各自定义色彩/字体/圆角。

## 5. 会话与启动

- systemd 作为 init 与服务管理。
- 会话入口：`hash-session.target` → `hash-compositor.service`（HashWM）→ HashShell。
- greetd 或自研 HashLogin 作为显示管理器，二选一在 Phase 3 通过原型评估。
- Display Manager、音频、网络均走标准 systemd unit / D-Bus 激活。

## 6. 软件生态兼容

优先级：

1. Debian DEB / APT（原生首选，官方源 + 国内镜像）。
2. Flatpak（含 Flathub，配置国内镜像可选）。
3. AppImage（不安装、可选集成菜单）。
4. Wine / Proton（游戏与 Windows 应用，独立验证）。
5. Electron/GTK/Qt 常规应用（经 XWayland 或原生 Wayland）。

原则：不要求 HashOS 专属重新编译；隔离环境验证其他发行版软件包；绝不混装 Fedora/Arch RPM 到 dpkg 系统；兼容性结论必须有测试记录支撑，不虚报。

## 7. 语言策略

- Rust：compositor、桌面应用、安装器等核心代码。
- C：仅在必须调用的底层系统接口时使用（尽量由系统库/已有 crate 覆盖）。
- TypeScript：仅用于 HashShell 等场景中适合做独立 UI 模块时，且必须说明理由。
- Python：构建脚本、CI 辅助、测试工具。
- Shell：系统集成脚本（mkinitcpio/更新钩子等）。
- 任何语言选择偏离上述策略需在报告中说明原因并获批准。

## 8. 安装与文件系统

- Live USB 启动 → HashInstaller 图形安装。
- 默认文件系统：ext4（稳定、通用、易修复）。
- 可选：btrfs（快照/压缩，HashInstaller 中提供）。
- 分区方案提供"简单/手动"两种模式，默认 UEFI+ext4 单根分区（可选独立 /home）。
- APT 用于系统更新；HashUpdate 只是前端，不自建包管理器。

## 9. 构建与 CI

- 所有构建在 **GitHub Actions** 完成：chroot、live-build、ISO、QEMU 冒烟测试、基准。
- 本地仅做源码编辑与轻量检查。
- 构建产物（ISO、日志、测试报告）作为 Actions artifacts 保存。
- 构建基于 Debian Stable 官方仓库 + HashOS 自有仓库配置。

## 10. 质量与度量

- 每个 Phase 有明确验收标准，见 phase1-plan.md 及后续计划。
- 兼容性与性能测试方案见 compat-testing.md / benchmarks.md。
- 未通过真实硬件/真实软件的验证不得宣称支持。
