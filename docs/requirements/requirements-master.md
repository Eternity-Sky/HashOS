# HashOS 产品需求总表 v1.0

- 任务编号：T0.3
- 日期：2027-01-01
- 来源：项目负责人《HashOS 项目正式启动指令 v1.0》+ 仓库已有 Phase 0 架构文档（commit 9fecfb3 / 66f4681）
- 状态说明：**已确认** = 负责人已明确指令；**已归档** = Phase 0 文档中已定稿但待本次验收确认；**待批准** = 存在选项或冲突，需负责人决定。
- 优先级：P0 = 首发必须；P1 = 首发应做；P2 = 后续版本。

---

## 1. 产品定位（REQ-PROD）

| 编号 | 需求 | 优先级 | 阶段 | 验收标准 | 状态 |
|---|---|---|---|---|---|
| REQ-PROD-001 | 基于 Debian Stable（Debian 13 Trixie）的独立 Linux 桌面操作系统，不重写 Linux | P0 | 全程 | 基础系统为 Debian 13；不 fork 内核/systemd/APT/glibc | 已确认 |
| REQ-PROD-001a | 首发架构 x86_64，ARM64 列入未来路线图 | P0 | Phase 2 / Phase 9+ | ISO 仅 x86_64；ARM64 有评估文档 | 已确认 |
| REQ-PROD-002 | 定位：轻量、现代、精致、易用，适配新旧电脑 | P0 | 全程 | 性能与兼容性实测达标（见 REQ-LITE） | 已确认 |
| REQ-PROD-003 | 拥有自主桌面环境（HashWM、HashShell、HashTheme）与自主系统应用 | P0 | Phase 3-4 | 对应组件可在 ISO 中运行 | 已确认 |
| REQ-PROD-004 | 具备统一设计语言与品牌辨识度 | P1 | Phase 3+ | 所有自有应用只使用 HashTheme 令牌 | 已确认 |
| REQ-PROD-005 | 不重复造轮子，成熟上游基础设施优先复用 | P0 | 全程 | 技术选型表逐项注明上游复用 | 已确认 |

## 2. 设计语言（REQ-DES）

| 编号 | 需求 | 优先级 | 阶段 | 验收标准 | 状态 |
|---|---|---|---|---|---|
| REQ-DES-001 | 借鉴 macOS 的设计成熟度（统一语言、窗口管理、图标、布局、层级、交互、工作流），不照搬 | P1 | Phase 3 | 设计规范文档 + 主题令牌 | 已确认 |
| REQ-DES-002 | 禁止：大面积毛玻璃、到处透明面板、液态玻璃、过度渐变、过度圆角、夸张阴影、无意义装饰、强 AI 感 UI、过度动画、牺牲性能的视觉 | P0 | Phase 3+ | 设计评审逐项检查，无违规 | 已确认 |
| REQ-DES-003 | 视觉特点：现代简洁优雅、哑光材质、实体色块、适度阴影、精确间距、高质量排版、统一图标、克制动画、清晰层级、品牌辨识度 | P1 | Phase 3+ | 设计规范 + 内置主题体现上述特点 | 已确认 |
| REQ-DES-004 | 同时支持浅色与深色主题 | P0 | Phase 3 | Hash Dark / Hash Light 可切换 | 已确认 |
| REQ-DES-005 | 逐步建立 HashOS 自有设计语言，不复制其他系统 | P1 | Phase 3+ | 设计文档与令牌独立维护 | 已确认 |

## 3. 轻量化与性能（REQ-LITE）

| 编号 | 需求 | 优先级 | 阶段 | 验收标准 | 状态 |
|---|---|---|---|---|---|
| REQ-LITE-001 | 减少后台常驻进程与不必要系统服务，避免重复桌面组件 | P0 | Phase 3-5 | 空闲进程清单评审；无重复组件 | 已确认 |
| REQ-LITE-002 | 不引入庞大 UI 框架；控制内存分配；减少不必要依赖 | P0 | 全程 | 依赖清单评审，新增依赖需说明理由 | 已确认 |
| REQ-LITE-003 | 优化窗口合成、动画与重绘 | P1 | Phase 3+ | 合成器无持续空转重绘；帧率与延迟有实测 | 已确认 |
| REQ-LITE-004 | 优化启动速度 | P1 | Phase 5-6 | systemd-analyze + ready marker 实测 | 已确认 |
| REQ-LITE-005 | 支持关闭动画与视觉特效 | P0 | Phase 3 | 设置项生效，动画全部可关闭 | 已确认 |
| REQ-LITE-006 | 提供两种运行策略：标准模式（完整视觉）与轻量模式（减少动画、阴影、非必要效果） | P0 | Phase 3 | 设置中可手动切换，两种模式均有实测对比 | 已确认（已在 ARCHITECTURE.md §11 补充） |
| REQ-LITE-007 | 硬件检测可推荐模式，但用户可手动切换 | P1 | Phase 3 | 首启/设置中给出推荐，不强制，用户可手动覆盖；不写死未经实测的阈值；推荐不自动关闭功能 | 已确认（策略见 ARCHITECTURE.md §11） |
| REQ-LITE-008 | 桌面空闲内存目标 ≤ 1GB（待实测） | P1 | Phase 6 | 物理机 + QEMU 实测报告 | 已确认（目标，非承诺） |
| REQ-LITE-009 | SSD 参考环境冷启动到可用桌面目标 ≤ 25 秒（待实测） | P1 | Phase 6 | 基准测试报告 | 已确认（目标，非承诺） |
| REQ-LITE-010 | ISO 体积目标 ≤ 3.5GB（待实测） | P1 | Phase 5-6 | ISO 大小记录 | 已确认（目标，非承诺） |
| REQ-LITE-011 | 未实测不得宣称达成性能目标 | P0 | 全程 | 报告无未实测宣称 | 已确认 |

## 4. 系统底层与技术架构（REQ-ARCH）

| 编号 | 需求 | 优先级 | 阶段 | 验收标准 | 状态 |
|---|---|---|---|---|---|
| REQ-ARCH-001 | 基础：Debian 13 Trixie、Debian Stable 生态、Linux 上游内核、systemd、glibc、D-Bus、Wayland、XWayland、PipeWire、NetworkManager、Mesa、udev | P0 | Phase 2；Phase 5 | Debian 13 基线；各组件在 ISO 中启用 | 已确认 |
| REQ-ARCH-002 | HashWM 使用 Smithay（Rust）自主实现 Wayland Compositor，拥有自有窗口管理与合成逻辑 | P0 | Phase 3 | HashWM 可独立启动并管理窗口 | 已确认 |
| REQ-ARCH-003 | HashShell 为自主桌面 Shell，含顶部面板、Dock、工作区、窗口管理、应用启动器、通知中心、快速设置、锁屏、桌面设置、系统状态 | P0 | Phase 3 | 各模块可在会话中工作 | 已确认 |
| REQ-ARCH-004 | HashTheme 为统一主题系统 | P0 | Phase 3 | 令牌数据 + 运行时切换 | 已确认 |
| REQ-ARCH-005 | 开发语言：Rust 为主，C 仅必要底层接口，Python 自动化/构建，Shell 系统集成，TypeScript 仅适合的独立 UI 模块 | P0 | 全程 | 新增语言使用需报告理由 | 已确认 |
| REQ-ARCH-006 | 不擅自改变已确定的核心架构 | P0 | 全程 | 变更需先分析、提方案、获批 | 已确认 |
| REQ-ARCH-007 | XWayland 兼容层默认启用，用户可关闭 | P1 | Phase 3/5 | 设置项存在且有效 | 已归档（Phase 0 文档） |
| REQ-ARCH-008 | 会话由 systemd 管理（`hash-session.target` → HashWM → HashShell） | P1 | Phase 3/5 | unit 文件入库并被 ISO 启用 | 已归档（Phase 0 文档） |
| REQ-ARCH-009 | 不引入 Snap 为主要分发；不 fork GNOME/KDE；不混装非 Debian 包到基础系统 | P1 | 全程 | 选型与构建检查 | 已归档（Phase 0 文档） |

## 5. 桌面环境与自主应用（REQ-APP）

| 编号 | 组件 | 优先级 | 阶段 | 验收标准 | 状态 |
|---|---|---|---|---|---|
| REQ-APP-001 | HashFiles 文件管理器（Rust） | P1 | Phase 4 | 可浏览/复制/移动/删除，中文路径正常 | 已确认 |
| REQ-APP-002 | HashSettings 系统设置（Rust，中文界面） | P0 | Phase 4 | 主题/模式/网络/显示/语言等基础设置可用 | 已确认 |
| REQ-APP-003 | HashStore 软件商店（DEB/Flatpak/AppImage） | P1 | Phase 4 | 可检索并安装上述来源软件 | 已确认 |
| REQ-APP-004 | HashTerminal 终端（Rust） | P1 | Phase 4 | 可作为默认终端使用，中文显示正常 | 已确认 |
| REQ-APP-005 | HashLogin 登录管理（Rust）：greetd 的图形 greeter，在用户会话之前运行，不是用户会话 HashWM 的客户端 | P0 | Phase 3-4 | 登录/锁屏流程可用；架构关系按 ARCHITECTURE.md §12 执行；登录图形环境方案、实际交互、锁屏集成与实现细节经 Phase 3 原型验证 | 已确认（架构关系已确定；登录图形环境具体方案与实现细节待原型验证） |
| REQ-APP-006 | HashWelcome 欢迎向导（中文，首启：语言/网络/镜像源/用户） | P1 | Phase 4 | 全新安装首次启动可完成向导 | 已确认 |
| REQ-APP-007 | HashTheme 主题管理（Rust） | P0 | Phase 3 | 可切换暗/亮与主题包 | 已确认 |
| REQ-APP-008 | HashUpdate 更新管理：APT 更新前端（检查、信息展示、执行更新与必要权限请求；使用 Debian APT/dpkg，不自建包管理器，不绕过系统包管理机制）；源码 `rust/hash-update/`，打包 `packages/hash-update/` | P1 | Phase 4 | 检查/安装更新可用，经系统包管理机制执行 | 已确认（FIX-T1.1-01 正式纳入架构） |
| REQ-APP-009 | HashInstaller 安装程序（Live 环境，中文，ext4 默认 / btrfs 可选） | P0 | Phase 5 | 可完成分区、安装、引导配置 | 已确认 |
| REQ-APP-010 | HashDesktop 桌面图标与小组件层（Phase 0 补充） | P2 | Phase 4+ | 桌面图标可用 | 已确认（FIX-T1.1-01 确认保留为正式规划模块） |
| REQ-APP-011 | 所有自有应用第一版支持 zh_CN / en 双语，禁止硬编码 UI 文案 | P1 | Phase 3-4 | i18n key 检查通过 | 已归档（localization.md） |

## 6. 软件兼容性（REQ-COMPAT）

| 编号 | 需求 | 优先级 | 阶段 | 验收标准 | 状态 |
|---|---|---|---|---|---|
| REQ-COMPAT-001 | 支持 APT、dpkg、DEB、Flatpak、AppImage | P0 | Phase 2/5/6 | 各来源软件在 ISO 中可安装/运行并有记录 | 已确认 |
| REQ-COMPAT-002 | 不创建专有包格式，不建封闭生态，不要求软件做 HashOS 特殊适配 | P0 | 全程 | 无专有包格式；标准 DEB 可直接安装 | 已确认 |
| REQ-COMPAT-003 | 兼容性结论必须有测试记录支撑，不虚报 | P0 | 全程 | docs/compat-matrix.md 标注环境与结果 | 已确认 |

## 7. 国内化（REQ-I18N）

| 编号 | 需求 | 优先级 | 阶段 | 验收标准 | 状态 |
|---|---|---|---|---|---|
| REQ-I18N-001 | 默认简体中文界面 | P0 | Phase 5 | 全新安装默认 zh_CN.UTF-8 | 已确认 |
| REQ-I18N-002 | 完整中文字体（Noto CJK SC 等） | P0 | Phase 5 | 中文无乱码/缺字 | 已确认 |
| REQ-I18N-003 | 默认输入法 Fcitx5，Wayland 下中文输入与候选框可用 | P0 | Phase 5-6 | 实测中文输入 | 已确认 |
| REQ-I18N-004 | 国内镜像源配置（清华/中科大/阿里云等，可选） | P0 | Phase 5 | 首启/设置可切换，apt update 可用 | 已确认 |
| REQ-I18N-005 | 中文安装向导 | P0 | Phase 5 | HashInstaller 中文完整 | 已确认 |
| REQ-I18N-006 | 中文系统设置 | P0 | Phase 4 | HashSettings 中文完整 | 已确认 |
| REQ-I18N-007 | 中文文档 | P1 | 全程 | 用户文档中文版 | 已确认 |
| REQ-I18N-008 | 保留英文语言支持 | P0 | Phase 5 | en_US 可完整切换 | 已确认 |

## 8. 构建与发布（REQ-BUILD）

| 编号 | 需求 | 优先级 | 阶段 | 验收标准 | 状态 |
|---|---|---|---|---|---|
| REQ-BUILD-001 | Debian live-build 为主要 ISO 构建工具 | P0 | Phase 1/5 | live-build 配置入库并可产出 ISO | 已确认 |
| REQ-BUILD-002 | GitHub Actions 自动化构建 | P0 | Phase 1 | workflows 可运行并产出 artifact | 已确认 |
| REQ-BUILD-003 | QEMU 自动启动测试 | P0 | Phase 1/6 | ISO 在 QEMU 中启动到可验证状态并保存日志 | 已确认 |
| REQ-BUILD-004 | 支持 Live USB 启动 | P0 | Phase 6 | hybrid ISO 可写入 U 盘启动 | 已确认 |
| REQ-BUILD-005 | 自主 HashInstaller 安装到磁盘 | P0 | Phase 5 | 安装后可重启进入系统 | 已确认 |
| REQ-BUILD-006 | 默认 ext4，可选 Btrfs | P0 | Phase 5 | 两种文件系统安装均实测 | 已确认 |
| REQ-BUILD-007 | 不要求购买服务器；构建产物可通过 GitHub Actions Artifacts 保存 | P0 | 全程 | 无自购服务器依赖 | 已确认 |
| REQ-BUILD-008 | GPG 私钥不得进入普通 CI | P0 | Phase 1-6 | CI 配置检查 | 已确认（phase1-plan.md 与 debian-build.md 已修订：发布在隔离签名环境签名） |

## 9. 工程纪律（REQ-ENG）

| 编号 | 需求 | 优先级 | 阶段 | 验收标准 | 状态 |
|---|---|---|---|---|---|
| REQ-ENG-001 | 每个任务有编号和明确验收标准 | P0 | 全程 | 报告与计划均有编号和验收项 | 已确认 |
| REQ-ENG-002 | 不允许无计划大规模修改、删除测试过 CI、伪造测试结果 | P0 | 全程 | CI 与报告可追溯 | 已确认 |
| REQ-ENG-003 | 不允许提交密钥和敏感信息 | P0 | 全程 | secret scanning 保持开启；无密钥入库 | 已确认 |
| REQ-ENG-004 | 不允许未经批准执行破坏性操作 | P0 | 全程 | 无强制推送、无覆盖 main、无清空仓库 | 已确认 |
| REQ-ENG-005 | 每个独立任务完成后立即汇报（规定 11 项字段） | P0 | 全程 | docs/reports/ 有完整报告 | 已确认 |
| REQ-ENG-006 | 发现架构问题先提分析和修改方案，不擅自改核心架构 | P0 | 全程 | 问题记录在报告并等待批准 | 已确认 |

---

## 需求差距与冲突清单（T0.3 审计产出）

| 编号 | 问题 | 影响需求 | 处理结果（2027-01-01，reboot/v1.0） |
|---|---|---|---|
| GAP-1 | 现有架构文档没有“标准模式 / 轻量模式”与硬件推荐设计 | REQ-LITE-006/007 | 已解决：ARCHITECTURE.md §11 新增两种运行模式、共同约束与硬件模式推荐策略（评估内存、GPU/驱动、是否软件渲染；按实际设备推荐；用户可手动覆盖；不写死未经实测的硬件阈值；推荐不自动关闭用户功能）；hashwm-hashshell.md 增加 HashTheme 模式令牌 |
| GAP-2 | phase1-plan.md 风险表写“GPG 私钥存 GitHub Secrets”，与“私钥不得进入普通 CI”冲突 | REQ-BUILD-008 | 已解决：phase1-plan.md 与 debian-build.md 修订为普通 CI 不接触私钥，正式发布在隔离签名环境签名 |
| GAP-3 | README 仍写“Phase 0 等待批准”，与仓库实际已执行 T1.1 不符 | 文档一致性 | 已解决：README 更新为当前真实阶段与文档索引 |
| GAP-4 | 仓库无 LICENSE 文件，但 Cargo 声明 GPL-3.0-or-later | 合规 | 已解决：新增 GPL-3.0-or-later LICENSE，与 Cargo 声明核对一致 |
| GAP-5 | rust-toolchain.toml 使用浮动 `stable`，可复现性不足 | 构建复现 | 已解决：rust-toolchain.toml 与 ci.yml 固定为 1.101.0 |
| GAP-6 | HashLogin 与 greetd 的关系未定 | REQ-APP-005 | 已解决：ARCHITECTURE.md §12 明确 HashLogin 为 greetd 图形 greeter，greetd 管会话，PAM 管认证 |
| GAP-7 | main 分支无保护，CI 结果可被绕过 | 工程纪律 | 已解决：development.md 写入分支规则；PR 流程与 CI 验证后配置分支保护（结果见 T0 验收修订报告） |
| GAP-8 | HashShell/HashFiles 的 UI 框架（iced/slint/自研）未定 | 技术选型 | 文档整理已完成，技术决策延期至 Phase 3 原型验证。候选包括 iced、Slint、egui 和自研方案；technical-selection.md 已列为待验证项，未选定 |
