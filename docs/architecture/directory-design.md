# HashOS 项目目录设计 v1.0

```
HashOS/
├── README.md
├── AGENTS.md
├── LICENSE
├── .github/
│   └── workflows/
│       ├── ci.yml               # 代码检查（fmt/clippy/test）、DEB 构建
│       ├── iso.yml              # live-build ISO 构建（Scheduled + tag）
│       └── qemu-test.yml        # QEMU 冒烟/兼容/基准测试
├── docs/
│   ├── architecture/            # 本目录（Phase 0 产物）
│   ├── reports/                 # HashOS Development Report 归档
│   ├── compat-matrix.md         # 兼容性测试结果矩阵（随测试更新）
│   └── benchmarks/              # 性能基准结果归档
├── build/                       # 构建系统（Python/Shell）
│   ├── mkosi/ 或 live-build/    # Phase 1 选型后落地
│   ├── chroot/                  # chroot 构建脚本
│   ├── package-repo/            # HashOS 自有 APT 仓库生成
│   └── tools/                   # 辅助脚本（签名、manifest、日志归档）
├── packages/                    # 自有 DEB 源（每个组件一目录）
│   ├── hash-theme/
│   ├── hash-wm/
│   ├── hash-shell/
│   ├── hash-desktop/
│   ├── hash-files/
│   ├── hash-settings/
│   ├── hash-store/
│   ├── hash-terminal/
│   ├── hash-update/             # APT 更新前端（不自建包管理器）
│   ├── hash-login/
│   ├── hash-welcome/
│   ├── hash-installer/
│   ├── hash-i18n/               # 语言包/输入法/字体 metapackage
│   └── hashos-meta/             # metapackage（hashos-desktop 等）
├── rust/                        # Rust workspace（所有自主组件源码）
│   ├── Cargo.toml               # workspace root
│   ├── hash-theme/
│   ├── hash-wm/
│   ├── hash-shell/
│   ├── hash-desktop/
│   ├── hash-files/
│   ├── hash-settings/
│   ├── hash-store/
│   ├── hash-terminal/
│   ├── hash-update/
│   ├── hash-login/
│   ├── hash-welcome/
│   └── hash-installer/
├── assets/
│   ├── icons/                   # HashOS 图标源（SVG）
│   ├── themes/                  # HashTheme 内置主题数据
│   ├── wallpapers/
│   └── branding/                # logo、splash、Plymouth 主题源
├── config/
│   ├── live-build/              # live-build 配置（auto/config、package-lists）
│   ├── apt/                     # sources.list 模板、preferences、keyring
│   ├── systemd/                 # 自有 unit 文件
│   ├── networkmanager/
│   └── installer/               # preseed/autoinstall 类配置（如需要）
├── tests/
│   ├── unit/                    # 单元测试（随代码）
│   ├── integration/             # 集成测试脚本
│   ├── compat/                  # 兼容性测试定义（见 compat-testing.md）
│   └── benchmarks/              # 基准测试脚本与结果
├── scripts/                     # 开发辅助脚本
└── third-party/                 # 记录（不 vendor）许可与补丁说明
```

## 约定

- 每个 `packages/hash-*/debian/` 下为标准 debian/ 打包目录；`rust/hash-*/` 为对应源码。
- 版本统一走 git tag + `debian/changelog`；CI 负责生成 `.deb`、`Packages.gz`、`Release`。
- 文档与报告必须入库，报告存 `docs/reports/YYYY-MM-DD-<task>.md`。
- 构建产物一律不入库；仅存 manifest 与测试结果摘要。
- 应用之间不直接链接彼此私有代码；HashDesktop 作为 HashWM 提供的 layer-shell 协议客户端运行，打开目录使用 xdg-open、URI 处理或相应 D-Bus 接口，不链接 HashFiles 私有代码或内部 API。
