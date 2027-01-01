# HashOS Architecture Design v1.0

状态：v1.2（2027-01-01），已完成 T0 GAP 修订与 PR #2 审查修订（登录会话顺序、HashTheme 定位、layer-shell 协议边界）。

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
- 桌面壳层协议：HashWM 经 Smithay 的 `wlr_layer` 模块实现 `wlr-layer-shell-unstable-v1`；HashShell、HashDesktop 是用户会话中 HashWM 的 layer-shell 客户端。HashLogin 登录阶段不依赖用户会话 HashWM（见 §12）。

HashWM 不是 GNOME/KDE 的 fork，是独立 Smithay compositor；不允许"改主题后称为自主桌面"。

## 4. 桌面应用清单

| 组件 | 职责 | 语言 |
|---|---|---|
| HashShell | 面板、通知中心、概览、应用菜单、锁屏、OSD | Rust +（可选 TS 前端模块） |
| HashFiles | 文件管理器 | Rust |
| HashSettings | 系统设置 | Rust |
| HashStore | 应用商店（DEB/Flatpak/AppImage 聚合） | Rust |
| HashTerminal | 终端 | Rust |
| HashLogin | greetd 的图形 greeter（登录/锁屏界面；登录阶段运行于独立图形环境，不是用户会话 HashWM 的客户端） | Rust |
| HashWelcome | 首次启动向导（语言/网络/镜像源/用户） | Rust |
| HashDesktop | 桌面图标与小组件层（HashWM 的 layer-shell 客户端；打开目录经标准系统接口） | Rust |
| HashTheme | 设计令牌、主题数据模型、公共 API 与运行时切换（不是 Wayland 协议） | Rust（核心）+ 数据文件 |
| HashInstaller | 安装程序（Live 环境下运行） | Rust |
| HashUpdate | APT 更新前端（更新检查、信息展示、执行更新与必要权限请求；使用 Debian APT/dpkg，不自建包管理器） | Rust |

所有应用共享 HashTheme 的设计令牌，禁止各自定义色彩/字体/圆角。

应用之间不直接链接彼此的私有代码。跨进程交互只走标准系统接口：HashWM 提供 Wayland layer-shell 协议，HashDesktop 作为 layer-shell 客户端运行；HashDesktop 打开目录使用 xdg-open、URI 处理或相应的 D-Bus 接口，不依赖 HashFiles 私有代码或内部 API。

## 5. 会话与启动

- systemd 作为 init 与服务管理。
- 会话入口：`hash-session.target` → `hash-compositor.service`（HashWM）→ HashShell。
- 显示管理采用 **greetd + HashLogin** 组合：greetd 负责会话管理与 PAM 调用，HashLogin 是 greetd 的图形 greeter（职责边界见 §12）。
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
- APT 用于系统更新；HashUpdate 只是 APT 更新前端，负责更新检查、更新信息展示、更新操作和必要的权限请求，不自建包管理器，不绕过系统包管理机制。

## 9. 构建与 CI

- 所有构建在 **GitHub Actions** 完成：chroot、live-build、ISO、QEMU 冒烟测试、基准。
- 本地仅做源码编辑与轻量检查。
- 构建产物（ISO、日志、测试报告）作为 Actions artifacts 保存。
- 构建基于 Debian Stable 官方仓库 + HashOS 自有仓库配置。

## 10. 质量与度量

- 每个 Phase 有明确验收标准，见 phase1-plan.md 及后续计划。
- 兼容性与性能测试方案见 compat-testing.md / benchmarks.md。
- 未通过真实硬件/真实软件的验证不得宣称支持。

## 11. 运行模式：标准模式与轻量模式

HashOS 提供两种运行模式，由用户在设置中手动切换；首次启动时可根据硬件检测给出推荐，但不强制。

| 项目 | 标准模式 | 轻量模式 |
|---|---|---|
| 定位 | 完整 HashOS 视觉体验 | 低资源占用，适配老电脑与软件渲染环境 |
| 动画 | 使用 HashTheme 的标准动效时长 | 关闭非必要动画，只保留必要的即时应答 |
| 阴影 | 适度实体阴影 | 去除窗口/面板阴影，用细边框与明度差区分层级 |
| 半透明 | 仅允许克制的实体色块叠层，不使用毛玻璃/液态玻璃 | 全部使用不透明实体色 |
| 合成与重绘 | 正常合成，避免持续空转重绘 | 减少重绘区域，拖动/缩放走轻量路径 |
| 过渡效果 | 面板/菜单/工作区使用克制的过渡 | 去掉过渡，直接切换 |

共同约束：

1. 两种模式共享同一套 HashTheme 设计语言：同一色彩体系、间距栅格、圆角语义、字体层级与图标系统。
2. 轻量模式只减少动画、阴影和非必要效果，不改变布局、控件形态和交互逻辑，不能退化成过时的桌面。
3. 所有效果都必须可以关闭；核心功能不得只存在于标准模式。
4. 模式以 HashTheme 令牌表达（如 `motion.enabled`、`elevation.level`、`surface.opacity`），由 HashWM 与 HashShell 统一读取；应用不得自行决定模式。
5. 模式切换实时生效并持久化到用户配置，不需要注销。
6. 两种模式的资源占用与响应差异必须有实测数据（见 benchmarks.md），未实测不得宣称达标。

### 硬件模式推荐策略

首次启动与硬件变化时，系统按以下原则评估并给出推荐，而不是写死规则：

1. 评估可用内存（总量与可用量）。
2. 评估 GPU 与驱动能力。
3. 评估是否使用软件渲染。
4. 根据实际设备情况推荐标准模式或轻量模式。
5. 用户始终可以手动覆盖推荐；手动选择后不再被自动推荐覆盖。
6. 不允许未经实测就写死具体硬件阈值；阈值必须来自 Phase 2/6 的实测数据，并在文档中记录测量环境。
7. 推荐模式不意味着自动关闭用户功能：推荐只影响默认的模式选择，不删除或禁用任何功能与设置项。

- 推荐逻辑属于 HashSettings 与会话启动层，结果通过 HashTheme 模式令牌生效。
- 硬件检测失败或信息不足时不给出推荐，由用户手动选择。

## 12. 显示管理职责边界：HashLogin / greetd / PAM

| 组件 | 负责 | 不负责 |
|---|---|---|
| greetd | 显示管理器与会话管理：管理登录终端、启动 greeter、调用 PAM 认证、按认证结果启动或结束用户会话 | 不绘制任何界面 |
| HashLogin | greetd 的图形 greeter：登录界面、锁屏界面、用户列表、会话选择、关机/重启入口；把用户输入交给 greetd IPC | 不直接调用 PAM、不管理会话、不直接启动 HashWM/HashShell、不保存明文密码 |
| PAM | 凭据校验与会话准备（`pam_unix`、`pam_systemd` 等标准模块） | 不包含界面逻辑 |

流程：`greetd` 启动 `HashLogin`（greeter）→ 用户提交凭据 → `greetd` 调 PAM 校验 → 成功后 `greetd` 以该用户启动 `hash-session.target`（HashWM → HashShell）。

- HashLogin 退出后 greetd 重新拉起 greeter，支持注销与切换用户。
- 锁屏复用 HashLogin 的界面组件代码，在用户会话内由 HashShell 的 layer-shell 锁屏层触发并呈现。
- 该边界为已确认架构，不再在 greetd 与自研显示管理器之间二选一。

### HashLogin 的运行顺序与图形环境

- HashLogin 由 greetd 在用户会话启动之前拉起，运行在 greetd 提供的 greeter 图形环境中。
- HashLogin 不是用户会话中 HashWM 的客户端，不得假设可以连接尚未启动的 HashWM，也不得依赖用户会话 compositor。
- HashShell、HashDesktop 才是用户会话中 HashWM 的 layer-shell 客户端。
- 登录图形环境采用独立 Wayland compositor 还是其他合理实现（例如专用最小 compositor），尚未验证定案，标记为 Phase 3 原型待验证项；不得将未经验证的方案写成已确定。
