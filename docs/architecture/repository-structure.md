# HashOS 仓库结构审查与模块边界（T1.1）

- 任务编号：T1.1
- 日期：2027-01-01
- 基线：`main` @ `afb14be`
- 依据：`docs/architecture/ARCHITECTURE.md`、`directory-design.md`、`module-dependencies.md`、`technical-selection.md`、`docs/requirements/requirements-master.md`
- 编号说明（FIX-T1.1-01）：本文件中的 T1.1 指当前 T1 执行计划（工程基础建设）；`phase1-plan.md` 的旧构建任务编号已统一重命名为 `LEGACY-PHASE1-01` 至 `LEGACY-PHASE1-06`，不再与本阶段 T1.x 混用。

## 1. 现有目录审查（实际文件，不含 `.git` 与构建产物）

```
HashOS/
├── .github/workflows/ci.yml
├── .gitignore
├── AGENTS.md
├── LICENSE
├── README.md
├── rust-toolchain.toml
├── docs/
│   ├── architecture/    （11 份架构文档 + 本文件）
│   ├── requirements/    （requirements-master.md）
│   ├── reports/         （4 份报告）
│   └── development.md
└── rust/
    ├── Cargo.toml       （workspace：members = ["hash-theme"]）
    ├── Cargo.lock
    └── hash-theme/      （设计令牌最小库，零第三方依赖，6 个单元测试）
```

结论：

- 当前只有 `docs/` 与 `rust/` 两个顶层目录有实际内容。
- `packages/`、`config/`、`build/`、`tests/`、`assets/`、`scripts/`、`third-party/` 尚未创建。
- Rust workspace 只有 `hash-theme` 一个成员，符合当前阶段需要。

## 2. 目录创建规则

1. **不创建空目录**：目录在第一次有真实内容时创建，并随该内容同一次提交入库。
2. 每个目录只放约定职责内的文件；不放占位 `.gitkeep`、空 `README` 或无意义骨架。
3. `packages/` 与 `rust/` 中每个组件成对出现：源码在 `rust/<crate>/`，DEB 打包在 `packages/<crate>/debian/`。
4. 构建产物（`target/`、`*.iso`、`*.deb`、日志）不入库，规则见 `.gitignore`。

## 3. 目录与创建时机

| 目录 | 职责 | 当前状态 | 首次创建时机 |
|---|---|---|---|
| `rust/` | Rust workspace 根，全部自主组件源码 | 已存在 | — |
| `docs/` | 架构、需求、开发说明、报告 | 已存在 | — |
| `.github/workflows/` | CI 与构建工作流 | 已存在（`ci.yml`） | — |
| `packages/` | 每个自有组件的 `debian/` 打包目录与 metapackage | 未创建 | 开始打包第一个自有组件（DEB 流水线任务） |
| `config/` | live-build、APT 源模板、systemd unit、NetworkManager、安装器配置 | 未创建 | 开始系统集成/ISO 构建配置时；`config/apt/` 在首个 APT 仓库模板落地时创建 |
| `build/` | 构建脚本（live-build、chroot、APT 仓库生成、辅助工具） | 未创建 | 与 `config/` 同批，在首个脚本真实可用时创建 |
| `tests/` | 跨组件集成、兼容性、基准脚本 | 未创建 | 首个非单元测试的真实脚本入库时；单元测试保留在各 crate 内 |
| `assets/` | 图标、主题数据、壁纸、品牌资源 | 未创建 | Phase 3 设计资源落地时 |
| `scripts/` | 开发辅助脚本 | 未创建 | 仅在确有可复用辅助脚本时创建 |
| `third-party/` | 第三方许可与补丁记录（不 vendor） | 未创建 | 首次引入需记录许可/补丁的第三方内容时 |

## 4. 模块清单：职责、路径、依赖方向与边界

依赖方向规则：**上层依赖下层，不允许反向依赖**；同层之间只通过明确的接口或 D-Bus/Wayland 标准协议通信。

| 模块（crate） | 源码路径 | DEB 路径 | 职责 | 允许依赖 | 禁止依赖 | 计划阶段 | 当前状态 |
|---|---|---|---|---|---|---|---|
| HashTheme (`hash-theme`) | `rust/hash-theme/` | `packages/hash-theme/` | 设计令牌（颜色、间距、圆角、动效、模式）与主题数据模型；最底层 | 无（叶子模块） | 任何 Hash 应用或系统服务 | Phase 3 | 源码已有；DEB 未建 |
| HashWM (`hash-wm`) | `rust/hash-wm/` | `packages/hash-wm/` | Wayland compositor：DRM/GBM、输入、窗口管理、工作区、XWayland 管理；实现 `wlr-layer-shell-unstable-v1`（Smithay `wlr_layer` 模块） | Smithay、wayland-rs、drm/gbm、libinput、xkbcommon、logind；HashTheme 公共 API/设计令牌 | 任何 Hash 应用（含 HashShell、HashDesktop、HashLogin） | Phase 3 | 未创建 |
| HashShell (`hash-shell`) | `rust/hash-shell/` | `packages/hash-shell/` | 桌面 Shell：顶部面板、Dock、工作区、窗口管理界面、启动器、通知中心、快速设置、锁屏、桌面设置、系统状态 | HashTheme、Wayland layer-shell（`wlr-layer-shell-unstable-v1`，由 HashWM 提供）、ext-foreign-toplevel-list、D-Bus（NM/PipeWire/logind） | HashWM 内部实现；桌面 compositor 逻辑 | Phase 3 | 未创建 |
| HashFiles (`hash-files`) | `rust/hash-files/` | `packages/hash-files/` | 文件管理器 | HashTheme、xdg-desktop-portal、D-Bus trash | HashWM 内部实现 | Phase 4 | 未创建 |
| HashSettings (`hash-settings`) | `rust/hash-settings/` | `packages/hash-settings/` | 系统设置（主题、模式、网络、显示、语言、代理等） | HashTheme、D-Bus（NM/logind/PipeWire）、polkit、硬件检测接口 | HashWM 内部实现 | Phase 4 | 未创建 |
| HashLogin (`hash-login`) | `rust/hash-login/` | `packages/hash-login/` | greetd 的图形 greeter（登录/锁屏界面）；通过 greetd IPC 提交凭据；登录阶段运行于独立图形环境（方案待 Phase 3 原型验证） | HashTheme、greetd IPC、greeter 图形环境（待验证，不依赖用户会话 HashWM） | PAM 直接调用、会话管理、作为用户会话 HashWM 的 layer-shell 客户端、直接启动 HashWM/HashShell | Phase 3-4 | 未创建 |
| HashStore (`hash-store`) | `rust/hash-store/` | `packages/hash-store/` | 应用商店：DEB/APT、Flatpak、AppImage 聚合 | HashTheme、Flatpak D-Bus、apt/dpkg 接口、AppImage 元数据 | 自建包管理器或专有包格式 | Phase 4 | 未创建 |
| HashTerminal (`hash-terminal`) | `rust/hash-terminal/` | `packages/hash-terminal/` | 终端模拟器 | HashTheme、终端内核库（待 Phase 3/4 评估） | HashWM 内部实现 | Phase 4 | 未创建 |
| HashUpdate (`hash-update`) | `rust/hash-update/` | `packages/hash-update/` | APT 更新前端：更新检查、更新信息展示、更新操作与必要的权限请求；使用 Debian APT/dpkg 体系 | HashTheme、Debian APT/dpkg 系统接口、polkit（必要权限请求） | 自建包管理器、绕过系统包管理机制、成为底层包管理服务 | Phase 4 | 正式架构已确认（FIX-T1.1-01），未创建 |
| HashInstaller (`hash-installer`) | `rust/hash-installer/` | `packages/hash-installer/` | Live 环境安装程序：分区、格式化（ext4 默认 / btrfs 可选）、部署 rootfs、引导配置 | HashTheme、parted/lsblk、mkfs、grub-install | 日常会话运行时依赖 | Phase 5 | 未创建 |
| HashWelcome (`hash-welcome`) | `rust/hash-welcome/` | `packages/hash-welcome/` | 首次启动向导（语言、网络、镜像源、用户） | HashTheme、NetworkManager D-Bus；写 /etc 配置需 root（polkit 或安装期特权） | 直接保存明文密码 | Phase 4 | 正式架构规划模块（已确认保留），未创建 |
| HashDesktop (`hash-desktop`) | `rust/hash-desktop/` | `packages/hash-desktop/` | 桌面图标与小组件层（HashWM 提供的 layer-shell 协议客户端，桌面层） | HashTheme；Wayland layer-shell（`wlr-layer-shell-unstable-v1`，HashWM 提供协议）；打开目录用标准系统接口（xdg-open、URI 处理或相应 D-Bus 接口） | HashWM 内部实现；HashFiles 私有代码或内部 API | Phase 4+ | 正式架构规划模块（已确认保留），未创建 |
| hash-i18n metapackage | — | `packages/hash-i18n/` | 中文语言包、输入法（fcitx5）、字体依赖集合 | Debian 包依赖 | 代码逻辑 | Phase 5 | 未创建 |
| hashos-meta metapackage | — | `packages/hashos-meta/` | `hashos-desktop` 等元包 | 自有包 | 代码逻辑 | Phase 5 | 未创建 |

## 5. 分层与依赖方向

```
HashTheme（叶子，所有 UI 的公共依赖）
      ▲
      │
HashWM（compositor，不依赖任何 Hash 应用）
      ▲ 标准 Wayland 协议（layer-shell / xdg-shell / ext-foreign-toplevel-list）
      │
HashShell / HashDesktop（用户会话中 HashWM 的 layer-shell 客户端）
      ▲
      │
HashFiles / HashSettings / HashStore / HashTerminal / HashWelcome / HashUpdate（应用层）
      ▲
      │（仅 Live 环境）
HashInstaller

独立于用户会话：greetd → HashLogin（图形 greeter，登录图形环境方案待 Phase 3 原型验证，不是 HashWM 的客户端）
```

- 系统服务（systemd、D-Bus、PipeWire、NetworkManager、Mesa、udev、Flatpak、XWayland）由 Debian Stable 提供，自主模块只做客户端集成，不 fork。
- 应用之间不直接链接彼此的私有代码；共享能力（设计令牌）只通过 `hash-theme` 公共 API 提供，跨进程状态走 D-Bus 或标准 Wayland 协议。
- HashWM 经 Smithay 的 `wlr_layer` 模块实现 `wlr-layer-shell-unstable-v1`；HashShell、HashDesktop 作为用户会话中的 layer-shell 客户端运行。HashLogin 是 greetd 的图形 greeter，在用户会话之前运行，不是用户会话 HashWM 的客户端。
- HashDesktop 打开目录时使用 xdg-open、URI 处理或适当的 D-Bus 接口，不链接 HashFiles 私有代码或内部 API。
- HashTheme 是主题公共 API、设计令牌与主题数据模型，不是 Wayland 协议；HashWM、HashShell、HashDesktop 等分别读取主题数据。
- `hash-theme` 保持零第三方依赖或最小依赖，不得反向依赖 UI 框架，保证 UI 框架待定（GAP-8）不被主题层锁死。
- `hash-wm` 与 `hash-shell` 严格分层：窗口如何显示归 compositor，用户如何交互归 shell。
- `hash-login` 按 `ARCHITECTURE.md §12`：greetd 管会话与 PAM，HashLogin 只做界面。
- `hash-installer` 只在 Live 环境运行，不进入日常会话依赖图。

## 6. 审查发现与处理结果

1. **HashUpdate 已正式纳入架构（FIX-T1.1-01，已解决）**：`directory-design.md` 已添加 `rust/hash-update/` 与 `packages/hash-update/`；`module-dependencies.md` 已添加构建期、运行时与模块依赖条目；`ARCHITECTURE.md` 与 `requirements-master.md` 同步说明。HashUpdate 只是 APT 更新前端（更新检查、信息展示、更新操作、必要权限请求），不自建包管理器，不绕过系统包管理机制，不成为底层包管理服务。
2. **任务编号冲突（FIX-T1.1-01，已解决）**：`phase1-plan.md` 的旧构建任务编号已全部重命名为 `LEGACY-PHASE1-01` 至 `LEGACY-PHASE1-06`，原有内容保留；当前 T1.x 编号以本轮 T1 执行计划为准。
3. **`hash-welcome` 与 `hash-desktop`（已核对一致）**：两份模块保留在正式架构规划中；名称、职责、依赖关系和计划阶段已在 `ARCHITECTURE.md`、`directory-design.md`、`module-dependencies.md` 与本文件间对齐。本轮不创建源码或 crate。
4. **Rust workspace 结构**：当前 `rust/` 是独立 workspace（根在 `rust/Cargo.toml`），已可正常构建；不调整位置，避免无意义迁移。
5. **HashDesktop 对 HashFiles 的直接依赖（PR #2 审查修订，已解决）**：原 `module-dependencies.md` 写有“HashFiles（打开目录）”，与“应用之间不直接链接私有代码”的原则冲突。已改为通过标准系统接口（xdg-open、URI 处理、相应 D-Bus 接口）打开目录；明确 HashWM 提供 layer-shell 协议、HashDesktop 作为 layer-shell 客户端运行；同步检查其他应用依赖，未发现其他应用间私有代码直接依赖。

## 7. T1.1 结论

- 现有结构符合已批准架构：`docs/` + `rust/` 已就位，没有空目录或冗余文件。
- HashUpdate 已纳入正式架构；HashWelcome、HashDesktop 保留为正式规划模块。
- 不创建任何新目录，不新增 crate。后续模块按 §3 的时机创建。
- 模块职责、依赖方向和边界按 §4、§5 固定；如与后续实现冲突，先提方案再修改。

## 8. FIX-T1.1-03 修订记录

- HashLogin 启动顺序：HashLogin 是 greetd 的图形 greeter，在用户会话之前运行，不是 HashWM 的 layer-shell 客户端；登录图形环境采用独立 Wayland compositor 或其他合理实现，方案待 Phase 3 原型验证。HashShell、HashDesktop 才是用户会话中 HashWM 的客户端。
- HashTheme 定位：主题公共 API、设计令牌与数据模型，不是 Wayland 协议；HashWM 与 HashShell 的窗口状态通信走标准 Wayland 协议或经评审的 IPC。
- layer-shell 协议：明确为 `wlr-layer-shell-unstable-v1`，HashWM 经 Smithay `wlr_layer` 模块实现，HashShell/HashDesktop 为客户端；Smithay 支持已在文档/源码层面核实，HashWM 实际集成待 Phase 3 验证。
