# HashOS 性能基准测试方案 v1.0

目标：量化"极致轻量化"。所有数字必须可复现：固定脚本、固定硬件/QEMU 规格、原始数据归档。

## 1. 指标体系

### 1.1 体积

- ISO 文件大小、squashfs 解压后 rootfs 大小、预装包数量、默认会话内存占用（空闲 idle RSS 合计）。

### 1.2 启动

- 冷启动到登录界面时间、登录到桌面可用时间（自动化：从 power-on/内核启动计时到 shell ready marker）。
- QEMU 下测 wall-clock；物理机测真实数据（标注机型）。

### 1.3 运行时

- 空闲 CPU 占用（%）、空闲内存（MiB）、Compositor 帧率与延迟（wayland 协议层统计或 smithay debug）。
- 应用启动时间：HashTerminal、HashFiles、Firefox 冷启动/热启动（代表性样本）。
- 100 窗口/工作区切换压力测试（脚本生成窗口）。

### 1.4 能耗（物理机，Phase 9+）

- 待机/典型办公功耗，对比参考发行版。

## 2. 测试环境

| 环境 | 用途 | 规格 |
|---|---|---|
| QEMU CI | 回归对比、自动化 | 固定 vCPU/内存（如 4C/8G）、virtio-gpu 或 bochs、记录 QEMU 版本 |
| 物理参考机 A | 低端老 PC | 定义待采购/用户提供，记录 CPU/GPU/内存 |
| 物理参考机 B | 主流机型 | 同上 |

- QEMU 结果标注"虚拟化环境，仅供趋势对比"；对外宣称性能需物理机数据。

## 3. 基准工具与方法

- 启动计时：systemd-analyze + 自研 ready marker（shell 写时间戳文件）。
- 内存/CPU：`smem`/`ps_mem` 或 `/proc` 采样脚本；桌面空闲 ≥10 分钟后取均值。
- 帧率：compositor 内置统计（smithay frame callbacks）或 `wayland-info`/外部工具。
- 应用启动：`hyperfine` 或脚本循环取中位数（≥10 次）。
- 对比基线：同硬件上 Debian + 一个轻量参考桌面（如 Xfce 或 labwc）作参照，非对标宣传。

## 4. 产出

- `docs/benchmarks/` 每次测试存档：`YYYY-MM-DD-<env>.md` + 原始日志/CSV。
- CI 中 `bench.yml`（可选 job）自动跑 QEMU 基准并把结果表格贴到 job summary。
- 每 Phase 报告必须包含与上一里程碑的对比，性能回退 >10% 需解释。

## 5. 当前目标（草案，待负责人确认）

- ISO ≤ 3.5 GB（含中文环境与核心应用）。
- 空闲内存 ≤ 1.0 GiB（不含 Firefox 等重型应用）。
- 冷启动到可用桌面 ≤ 25s（SATA SSD 参考机）。
- 以上为目标而非承诺；达成与否以实测报告为准。
