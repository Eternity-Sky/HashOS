# HashOS 软件兼容性测试方案 v1.0

原则：不虚报兼容性。每项"支持"结论必须有测试记录（环境、版本、步骤、结果、日志）。

## 1. 兼容性分层

| 层级 | 内容 | 验证环境 |
|---|---|---|
| L0 原生基础 | DEB 安装、APT 源、glibc ELF 执行 | chroot / QEMU 最小系统 |
| L1 Wayland 原生 | GTK4/Qt6 Wayland 应用、xdg-desktop-portal | QEMU + 真实 GPU 可选 |
| L2 X11 兼容 | XWayland 下运行 X11 应用 | QEMU ISO 会话内 |
| L3 Flatpak | Flathub 常用应用安装运行 | QEMU ISO 会话内 |
| L4 AppImage | 常见 AppImage 启动、集成菜单 | QEMU ISO 会话内 |
| L5 Wine/Proton | 代表性 Windows 应用与游戏 | 独立测试镜像/物理机 |
| L6 国产/国内软件 | WPS、输入法、网银控件等 | 物理机 + QEMU 双轨 |

## 2. 测试矩阵

维护 `docs/compat-matrix.md`，每行一款软件：

```
| 软件 | 类型(DEB/Flatpak/AppImage/Wine) | 版本 | Wayland/X11 | 结果(✅/⚠️/❌) | 测试日期 | 环境(QEMU/物理机) | 备注/日志链接 |
```

种子清单（随 Phase 推进扩充）：

- DEB/仓库：Firefox ESR、Chromium、LibreOffice、GIMP、VLC、Telegram、VS Code（deb 源）、WeChat（Linux 版）、网易云音乐。
- Flatpak：Flathub Top 50 常用应用抽样。
- AppImage：AppImage 官方示例 + 5-10 款流行 AppImage。
- Wine：Notepad++、7-Zip、典型国产软件安装器；Proton 经 Steam 验证（Phase 7+）。
- 输入法类：搜狗/百度输入法 Linux 版（若有）、RIME、fcitx5 全家桶。

## 3. 测试方法

### 3.1 自动化（CI/QEMU）

- QEMU 启动 ISO → 自动登录 → expect 脚本执行：
  - `apt install <pkg>` → 启动 → 截图/退出码。
  - `flatpak install flathub <app>` → 启动 → 截图。
  - AppImage `--appimage-extract-and-run` 或直接执行 → 截图。
- 截图 + 日志作为 artifact；矩阵由脚本汇总生成 Markdown 表格。
- 注意：QEMU(swiftshader/llvmpipe) 结果 ≠ 物理机结果；矩阵中必须标注环境。

### 3.2 物理机验证（人工/半自动）

- 新硬件平台、GPU 驱动、HiDPI、混合显卡必须物理机验证后才能标 ✅。
- 每个 Phase 结束输出兼容性报告（新增 ✅ / 回归 ❌）。

### 3.3 回归

- 每个里程碑 ISO 构建后跑兼容性 smoke 子集（约 20 款核心软件），全量矩阵每月/每版本跑一次。

## 4. 已知风险与预案

| 风险 | 预案 |
|---|---|
| NVIDIA 闭源 + Wayland 兼容问题 | 提供 X11 会话回退；HashSettings 显示驱动状态 |
| fcitx5 在 layer-shell 下的候选框定位 | Phase 3 原型即验证；备选 input-method-v2 自实现 |
| Wayland 原生应用比例不一 | 支持 fractional-scale；不支持的应用回退整数缩放 |
| Wine/Proton 性能 | 独立性能测试，不承诺"游戏可玩"除非实测 |
| 国产软件依赖老旧库/32位 | 评估 multiarch 与容器化（distrobox/flatpak），不进基础系统 |
| AppImage 集成菜单 | 采用 appimaged 或自研 .desktop 生成器，二选一 Phase 7 |

## 5. 报告纪律

- 兼容矩阵只由测试结果驱动更新；未测一律标"未测试"。
- ❌/⚠️ 必须写明现象、日志位置、是否计划修复。
