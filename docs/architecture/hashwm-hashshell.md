# HashWM 与 HashShell 架构 v1.0

## 1. 设计目标

- HashWM：轻量、自主、稳定的 Wayland compositor，基于 Smithay（Rust）。
- HashShell：自主桌面壳层，作为用户会话中 HashWM 的 layer-shell（`wlr-layer-shell-unstable-v1`）客户端提供全部系统交互。
- 二者严格分层：compositor 管"窗口如何显示"，shell 管"用户如何交互"。

## 2. HashWM（Compositor）

### 职责

- DRM/KMS 直接输出，GBM 渲染，支持多 GPU（简单场景：单 GPU + 多输出）。
- seat/输入：libinput 事件 → 焦点、键盘映射（xkbcommon）、指针约束。
- 窗口管理：XDG toplevel 的摆放、聚焦、移动/缩放/最大化、工作区。
- 协议支持：xdg-shell、`wlr-layer-shell-unstable-v1`（经 Smithay `wlr_layer` 模块）、xdg-decoration、viewport、fractional-scale（尽力）、pointer-constraints、tablet、输出配置。
- XWayland：可选启动，X11 客户端通过 xwayland 桥接。
- 会话集成：logind session、DRM 设备 fd 取回、VT 切换。
- 动画/特效：Phase 3 仅基础淡入淡出；模糊/特效后置且必须有软件渲染回退。

### 明确不做（v1.0）

- 不做插件系统、不做脚本扩展（避免 GNOME 式臃肿）。
- 不做 tiling WM（可后续评估；v1.0 浮动+工作区）。
- 不做 HDR/色彩管理高级特性。

### 内部结构（Rust）

```
hash-wm/
├── src/
│   ├── main.rs            # 入口：DRM/GBM/logind 初始化
│   ├── state.rs           # HashState（smithay delegate 汇总）
│   ├── backend/           # drm / winit(开发调试用) / headless(测试)
│   ├── input/             # seat、键盘、指针、tablet
│   ├── output/            # 输出管理、mode、scale
│   ├── space.rs           # 窗口布局与工作区
│   ├── xwayland.rs        # XWayland 管理（可选）
│   └── ipc.rs             # 与 HashShell 的状态同步通道
```

### 后端策略

- 生产：DRM/GBM 后端。
- 开发/测试：`winit` 后端（Linux 上开窗口调试）+ `headless` 后端（CI 无显示测试用）。
- 这保证 CI 可在 QEMU/无 GPU 环境跑单元与集成测试。

## 3. HashShell（桌面壳）

### 职责

- **面板**：顶部/底部可配置，时钟、托盘、网络/音量/电池状态、应用启动器入口。
- **通知中心**：接收 org.freedesktop.Notifications，历史列表、Do Not Disturb。
- **概览/工作区切换**：窗口缩略图、工作区切换动画。
- **应用菜单**：.desktop 文件解析（freedesktop menu spec 子集）、中文搜索。
- **锁屏/登录界面协同**：HashLogin 是 greetd 的图形 greeter，登录阶段先于用户会话运行，不是 HashWM 的客户端；锁屏复用 HashLogin 的界面组件代码，在用户会话内由 HashShell 的 layer-shell 锁屏层触发并呈现（职责边界见 ARCHITECTURE.md §12）。
- **OSD**：音量/亮度调节反馈。
- **系统交互**：关机/重启/注销（logind D-Bus）、锁屏快捷键。

### 与 compositor 的通信

- 走标准 Wayland layer-shell 协议（`wlr-layer-shell-unstable-v1`）渲染面板/通知/锁屏层（compositor 无需专有接口）；通知与锁屏层同样由 HashShell 作为 layer-shell 客户端呈现。
- 状态信息（工作区、窗口列表、焦点）通过 **ext-foreign-toplevel-list**（或 IPC 备选）获取；备选自研 D-Bus 服务 `org.hashos.WM`（若协议覆盖不足再启用，需评审）。
- 输入法：通过 input-method 协议对接 fcitx5（标准协议，不自研 IM 桥）。

### 内部结构（Rust）

```
hash-shell/
├── src/
│   ├── main.rs
│   ├── panel/         # 面板 UI 与状态
│   ├── overview/      # 概览/工作区 UI
│   ├── notifications/# 通知服务与 UI
│   ├── launcher/      # 应用菜单
│   ├── osd/           # 音量/亮度 OSD
│   ├── lockscreen/    # 锁屏
│   ├── theme/         # HashTheme 客户端绑定
│   └── services/      # NM/PipeWire/logind D-Bus 客户端
```

### UI 技术选型（Phase 3 原型评估后定稿）

- 候选：iced（Rust 原生、渲染简单）/ slint（声明式、性能好）/ 自研 Wayland layer-shell + 2D 绘制。
- 评估维度：Wayland layer-shell 支持、动画能力、包体积、中文文本整形（cosmic-text/harfbuzz）、主题热切换。
- HashTheme 是硬约束：无论选哪个 UI 框架，颜色/字体/圆角必须来自 HashTheme 令牌。

## 4. HashDesktop

- 桌面层（background layer）的图标与小组件容器，作为 HashWM 提供的 layer-shell（`wlr-layer-shell-unstable-v1`）协议客户端运行。
- 打开目录使用标准系统接口（xdg-open、URI 处理或相应 D-Bus 接口），不链接 HashFiles 私有代码或内部 API。
- 图标按 .desktop 文件 + 用户配置；支持拖拽排序、右键菜单、双击启动。
- 小组件：时钟/天气/系统监视（Phase 4+，v1.0 仅图标+壁纸）。

## 5. HashTheme（设计系统）

- 令牌格式：TOML/JSON 数据文件（颜色、字体族/字号、间距、圆角、动画时长、图标主题名）。
- 运行时：Rust 库，提供 `Theme` 对象 + 变更事件；应用启动与运行中均可热切换（暗/亮、主题包）。
- 主题包格式：目录含 `theme.toml` + 可选资源（壁纸、图标覆盖）。
- 内置主题：Hash Dark（默认）、Hash Light；用户主题放 `~/.local/share/hashos/themes/` 与 `/usr/share/hashos/themes/`。
- 模式令牌：`motion.enabled`、`elevation.level`、`surface.opacity` 等用于标准模式/轻量模式切换；两种模式共享同一令牌结构，只改变取值（见 ARCHITECTURE.md §11）。
- **HashTheme 不是 Wayland 协议**：它是设计令牌、主题数据模型与公共 API；HashWM、HashShell、HashDesktop 等分别读取主题数据，不存在“HashWM 输出 HashTheme 协议”。

## 6. 会话启动序列

```
greetd（会话管理，调用 PAM）
  └── HashLogin（greeter：登录界面，经 greetd IPC 提交凭据）
        └── 认证成功 → systemd --user 会话
              └── hash-session.target
                    ├── hash-wm.service        # compositor（DRM/GBM）
                    ├── hash-shell.service     # shell（layer-shell 客户端）
                    ├── hash-desktop.service   # 桌面层
                    ├── pipewire / wireplumber # 音频（systemd 已激活）
                    ├── NetworkManager         # 已激活
                    └── xwayland（由 hash-wm 按需拉起）
```

- greetd 负责会话管理，HashLogin 只负责图形界面，PAM 负责凭据校验；边界见 ARCHITECTURE.md §12。

## 7. layer-shell 协议与窗口状态通信

- 采用协议：`wlr-layer-shell-unstable-v1`（接口 `zwlr_layer_shell_v1` / `zwlr_layer_surface_v1`；wayland-protocols-wlr 当前修订版本为 v5）。
- HashWM 职责（服务端）：通过 Smithay 的 `smithay::wayland::shell::wlr_layer` 模块注册全局并实现 `WlrLayerShellHandler`（`WlrLayerShellState`、`delegate_layer_shell!`），处理 layer surface 的创建、layer/anchor/margin/exclusive zone/keyboard interactivity、映射到输出与输入焦点，并清理客户端退出后的状态。
- 客户端职责：HashShell、HashDesktop 绑定 `zwlr_layer_shell_v1` 并创建 layer surface（面板、通知、锁屏层、桌面层等）；它们不链接 HashWM 私有代码。
- HashLogin 不是用户会话 HashWM 的 layer-shell 客户端：登录阶段由 greetd 先启动 HashLogin，用户会话中的 HashWM 尚未启动。
- Smithay 支持情况（已核实到文档与源码层面，**尚未在 HashWM 中实际集成验证**）：Smithay master 源码存在 `src/wayland/shell/wlr_layer/` 模块；docs.rs 提供 `WlrLayerShellState`、`WlrLayerShellHandler`、`delegate_layer_shell!`；服务端协议绑定来自 `wayland_protocols_wlr::layer_shell::v1`；客户端侧 Smithay client-toolkit 提供 `shell::wlr_layer::LayerShell`，绑定版本范围 1..=5。以上不等于 HashWM 已实现该协议，实际支持必须在 Phase 3 原型与协议级测试中验证。
- 不支持时的处理策略：
  1. 生产环境 HashWM 必须实现该协议；若 Smithay 或运行环境暂不支持，必须记录问题并调整方案，不得假定可用。
  2. 客户端检测不到 `zwlr_layer_shell_v1` 全局时，必须清晰报错并退出或进入有明确诊断的降级模式，不得静默错位渲染。
  3. 开发/嵌套后端（如 winit）复用同一份 HashWM 协议实现；如有行为差异必须记录。
- HashWM 与 HashShell 的窗口状态通信：优先使用 `ext-foreign-toplevel-list` 等标准 Wayland 协议；若覆盖不足，再启用经评审的 IPC（如 `org.hashos.WM` D-Bus 服务）并记录评审结论。HashTheme 不参与该通信，也不是 Wayland 协议。

## 8. 测试策略

- hash-wm：headless 后端 + smithay 测试工具，CI 跑协议级单元测试。
- hash-shell：winit/嵌套 Wayland 或 headless 渲染截图测试（像素基线）。
- QEMU e2e：ISO 启动 → 自动登录 → 验证 shell 进程存活、可启动 HashTerminal、截屏。
