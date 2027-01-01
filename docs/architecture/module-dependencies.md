# HashOS 模块依赖关系 v1.0

## 构建期依赖（仓库 → 构建流程）

```
hashos-build (live-build / mkosi 脚本, Python/Shell)
  ├── debian-base (Debian Stable rootfs, debootstrap/mkosi)
  ├── hashos-packages (本仓库 packages/* DEB 源)
  │     ├── hash-theme, hash-shell, hash-files, hash-settings,
  │     │   hash-store, hash-terminal, hash-update, hash-login, hash-welcome,
  │     │   hash-installer, hash-desktop, hash-wm
  │     └── hash-i18n (语言包/输入法/字体 metapackage)
  └── live-image (live-build config → ISO)
        └── GitHub Actions workflow (全部执行)
```

## 运行时依赖（系统层 → 应用层）

```
Debian Stable 基础
  └── systemd / udev / dbus / logind
        └── 会话基础设施
              ├── NetworkManager ──→ HashShell（网络状态/小程序）
              ├── PipeWire ────────→ HashShell（音量 OSD）、HashStore（预览）
              ├── Flatpak ─────────→ HashStore、HashFiles（/var/lib/flatpak 挂载点）
              └── Mesa/DRM ────────→ HashWM（渲染器）
                    └── HashWM (compositor, Smithay)
                          ├── XWayland（可选子进程）
                          ├── HashShell（layer-shell 客户端：面板/锁屏/通知）
                          ├── HashDesktop（桌面层客户端）
                          └── Wayland 原生应用
                                ├── HashFiles / HashTerminal / HashSettings / HashStore / HashUpdate / HashWelcome
                                ├── 第三方 Wayland 应用（Firefox/Chromium 等）
                                └── X11 应用（经 XWayland）
                                      └── Wine/Proton 应用
```

## 自主应用间依赖

| 模块 | 依赖 |
|---|---|
| HashTheme | 无（最底层；所有 UI 组件依赖它的设计令牌） |
| HashShell | HashTheme；D-Bus（NetworkManager/PipeWire 状态）；可选 XDG portals |
| HashDesktop | HashTheme；Wayland layer-shell（由 HashWM 提供协议）；打开目录使用标准系统接口（xdg-open、URI 处理或相应 D-Bus 接口）。不链接 HashFiles 私有代码或内部 API |
| HashFiles | HashTheme；xdg-desktop-portal（文件选择器对接）；D-Bus trash |
| HashSettings | HashTheme；各 D-Bus 服务（NM/Power/PipeWire）；polkit |
| HashStore | HashTheme；Flatpak D-Bus API；apt/dpkg（DEB 源）；AppImage 元数据解析 |
| HashTerminal | HashTheme；可选 shell 集成（$TERM_PROGRAM） |
| HashLogin | greetd IPC（凭据经 greetd 转交，不直接调用 PAM）；HashTheme；登录阶段的图形环境（待 Phase 3 原型验证，不依赖用户会话 HashWM） |
| HashUpdate | HashTheme；Debian APT/dpkg 体系（经系统包管理接口调用）；polkit（必要的权限请求）。仅为更新前端，不自建包管理器，不绕过系统包管理机制，不成为底层包管理服务 |
| HashWelcome | HashTheme；NetworkManager D-Bus；写 /etc 配置需 root（polkit 或安装期特权） |
| HashInstaller | HashTheme；parted/lsblk（或 Rust 封装）、mkfs、grub-install；运行于 Live 环境 |
| HashWM | smithay、wayland-server、drm/gbm、seat/logind；读取 HashTheme 公共 API/设计令牌；与 HashShell 的窗口状态通信走明确的 Wayland 协议（如 ext-foreign-toplevel-list）或经评审的 IPC。HashTheme 不是 Wayland 协议，HashWM 不向 Shell“输出 HashTheme 协议” |

## 登录阶段与用户会话（顺序）

```
greetd（会话管理，调用 PAM）
  └── HashLogin（greeter，自带/独立图形环境，方案待验证；不是 HashWM 的客户端）
        └── 认证成功 → 启动用户会话（systemd --user）
              └── HashWM（compositor）
                    ├── HashShell（layer-shell 客户端）
                    └── HashDesktop（layer-shell 客户端）
```

- HashLogin 不能假设可以连接尚未启动的用户会话 HashWM；其登录图形环境采用独立 Wayland compositor 还是其他方案，需在 Phase 3 原型验证后定案。
- 锁屏复用 HashLogin 的界面组件代码，但在用户会话内由 HashShell 的 layer-shell 锁屏层呈现。

## 关键解耦点

- **HashTheme 与 UI 框架解耦**：UI 用 iced/slint/自研均可，主题是数据 + API。
- **HashShell 与 HashWM 解耦**：Shell 是 layer-shell 客户端，理论上可被其他 compositor 复用（便于测试）。
- **HashWM 与 layer-shell 客户端**：HashWM 通过 Smithay 的 `wlr_layer` 模块实现 `wlr-layer-shell-unstable-v1`；HashShell、HashDesktop 是用户会话中 HashWM 的 layer-shell 客户端，不链接 compositor 私有实现。HashLogin 不是 HashWM 的客户端：它在 greetd 阶段先于用户会话运行，用户会话中的 HashWM 尚未启动。
- **HashTheme 不是 Wayland 协议**：HashTheme 提供公共主题 API、设计令牌与主题数据模型；HashWM、HashShell、HashDesktop 等分别读取主题数据。HashWM 与 HashShell 的窗口状态通信由标准 Wayland 协议或经评审的 IPC 实现。
- **HashDesktop 与 HashFiles 解耦**：HashDesktop 不链接 HashFiles 的私有代码或内部 API；打开目录通过 xdg-open、URI 处理或适当的 D-Bus 接口等标准系统机制完成。
- **HashStore 与包管理解耦**：Flatpak/DEB/AppImage 各自 adapter，统一列表模型。
- **HashUpdate 与包管理解耦**：HashUpdate 只是 APT 更新前端，负责更新检查、更新信息展示、更新操作与必要的权限请求；使用 Debian 的 APT/dpkg 体系，不自建包管理器，不绕过系统包管理机制，也不是底层包管理服务。
- **HashInstaller 只在 Live 环境运行**，不进入日常会话依赖图。

## 循环依赖检查

当前设计无循环依赖：HashTheme 为叶子被依赖方；HashWM 不依赖任何 Hash 应用；HashShell 仅依赖系统服务与 HashTheme。所有应用之间均不直接链接彼此私有代码，跨应用交互只走标准系统接口（D-Bus、xdg-open/URI 处理、Wayland 协议）。
