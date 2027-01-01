# HashOS 技术选型清单 v1.0

原则：能用 Debian Stable 上游组件就不自研；自主代码只覆盖桌面与体验层。每项标注选型理由与备选。

## 基础系统

| 类别 | 选型 | 理由 / 备选 |
|---|---|---|
| 发行版基础 | Debian Stable（当前 stable，构建时冻结具体 point release） | 稳定、软件生态最大、兼容性最好 |
| 内核 | Linux 上游 stable（随 Debian） | 不自研、不 fork；新硬件支持跟随 Debian backports |
| 架构 | x86_64 首发；ARM64 列入路线图（Phase 9+） | 首发聚焦 |
| libc | glibc | 与 Debian 生态一致，最大兼容 |
| init | systemd | Debian 标准 |
| 包管理 | APT + dpkg | 标准，不自建包管理器 |
| 构建系统 | GitHub Actions（全部构建） | 项目要求：构建不在本地 |

## 图形 / 桌面

| 类别 | 选型 | 理由 / 备选 |
|---|---|---|
| 显示协议 | Wayland（主）+ XWayland（兼容） | 现代标准 + 兼容旧 X11 应用 |
| Compositor | **Smithay**（Rust） | 纯 Rust、自主可控、活跃维护 |
| 自主 Shell | HashShell（Rust） | 面板/通知/概览/锁屏/菜单 |
| 设计系统 | HashTheme（设计令牌 JSON/TOML + Rust 运行时） | 统一视觉、可换肤 |
| 桌面文件管理器 | HashFiles（Rust；UI 框架为待验证项，见下文“待验证 UI 框架”） | 自主应用 |
| 文件索引 | 不引入 tracker 等重型索引；HashFiles 直接读目录 | 轻量优先 |
| 终端 | HashTerminal（Rust；候选 alacritty/wezterm 内核或自研 VTE） | 自主应用 |
| 设置 | HashSettings（Rust） | 自主应用 |
| 应用商店 | HashStore（聚合 DEB/Flatpak/AppImage） | 自主应用 |
| 登录管理 | greetd（会话管理 + PAM）+ HashLogin（Rust 图形 greeter） | 已确认，职责边界见 ARCHITECTURE.md §12 |
| 首启向导 | HashWelcome（Rust） | 自主应用 |

## 多媒体 / 设备

| 类别 | 选型 |
|---|---|
| 音频/视频 | PipeWire + wireplumber（Debian 标准） |
| 显卡驱动 | Mesa（Intel/AMD/NVIDIA 开源）；NVIDIA 闭源驱动经 Debian non-free-firmware 提供 |
| 网络 | NetworkManager + iwd 或 wpa_supplicant（默认 NM+iwd，轻量） |
| 蓝牙 | bluez + blueman 或自研极简前端（Phase 5+ 评估） |
| 打印 | CUPS |
| 电源管理 | systemd-logind + TLP 可选 |

## 软件分发

| 类别 | 选型 |
|---|---|
| 官方源 | Debian 官方 + HashOS 自有仓库（预装 HashOS 应用更新） |
| 国内镜像 | 默认提供：清华 TUNA / 中科大 USTC / 阿里云；HashWelcome 首启可选 |
| Flatpak | Debian 包 + Flathub remote（可选国内镜像）；GNOME/KDE Runtime 精简化选型 Phase 7 评估 |
| AppImage | 支持运行 + 可选集成启动器（appimaged 或自研） |
| Wine/Proton | Debian wine / Valve Proton（经 Steam）/ wine-ge 等，独立验证 |

## 语言与工具链

| 类别 | 选型 |
|---|---|
| 系统核心语言 | Rust（stable channel，锁版本） |
| GUI 工具集 | 待验证项，不提前选定：iced、Slint（另保留 egui 作为对照） |
| Wayland 开发 | smithay + wayland-rs |
| 终端模拟 | alacritty_terminal / wezterm-term 或自研（Phase 5 评估） |
| 构建/CI 辅助 | Python 3 + Shell |
| 独立 UI 模块（可选） | TypeScript（需在报告说明理由） |

## 预装软件策略（候选，Phase 2/5 定稿）

- 必备：浏览器（Firefox ESR 或 Chromium 二选一待评估）、文件管理器、终端、文本编辑器、图像查看器、归档管理器、计算器。
- 中文必备：中文输入法（fcitx5 + 内置中文引擎或 RIME）、中文字体（Noto Sans/Serif CJK SC）、中文界面语言包。
- 原则：默认软件尽量少而精，控制 ISO 体积；重型软件经 HashStore 推荐。

## 待验证 UI 框架（GAP-8，尚未选定）

以下均为候选，不提前定稿。Phase 3 用同一组原型（HashFiles 列表视图 + HashShell 面板/启动器）实际对比后决定：

| 候选 | 说明 | 待验证项 |
|---|---|---|
| iced | Rust 原生、Elm 风格 | Wayland layer-shell 支持、中文排版、包体积、内存占用、主题热切换 |
| Slint | 声明式 UI | 同上 |
| egui | 即时模式（对照项） | 同上，重点看可访问性与排版质量 |
| 自研（Wayland layer-shell + 2D 绘制） | 完全可控 | 开发成本与长期维护风险 |

评估门槛：必须支持 HashTheme 令牌、中文文本整形、layer-shell、无持续空转重绘、可关闭动画。

## 明确不选

- 不 fork GNOME/KDE/任何桌面环境。
- 不用 Snap 作为主要分发（体积与自由度问题）。
- 不混装非 Debian 系软件包到基础系统。
- 不引入 Electron 作为 HashOS 自有应用框架（体积/性能与"极致轻量"冲突）；第三方 Electron 应用正常兼容即可。
