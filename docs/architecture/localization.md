# HashOS 中文化方案 v1.0

目标：简体中文默认界面、完整中文输入、中文字体、国内镜像与网络适配、中文帮助与软件推荐，同时保留完整英文支持。

## 1. 界面语言

- 默认 locale：`zh_CN.UTF-8`；语言列表 `zh_CN:en_US`。
- 所有 HashOS 自有应用第一版即支持 en/zh_CN 双语（i18n 从第一天做，不后补）。
- 实现：Rust 侧 `fluent` 或 `gettext`（Phase 3 选型，倾向 Fluent——更适合中文语序）；UI 框架绑定的 i18n 方案随 UI 选型确定。
- 文案管理：每应用 `locales/zh-CN.ftl`、`en-US.ftl` 入库；CI 检查缺失 key。

## 2. 输入法

- 默认：**fcitx5**（Wayland 原生支持较好）+ 内置中文引擎（libpinyin）或 RIME。
- 方案：fcitx5 + fcitx5-chinese-addons（拼音）+ fcitx5-rime（可选，用户自选）。
- HashWM 需支持 `input-method-v2` / `text-input-v3` 协议（Smithay 提供相应接口），与 fcitx5 对接；Phase 3 原型验证中文候选框定位与跟随。
- Wayland 下 fcitx5 走 im module/portal，避免 X11 依赖。

## 3. 字体

- 默认安装：Noto Sans CJK SC / Noto Serif CJK SC、Noto Sans（拉丁）、等宽字体（如 JetBrains Mono 或 Noto Sans Mono）。
- 字体回退由 fontconfig + HashTheme 字体栈保证；HashTheme 定义 `font-family` 列表含中英回退顺序。
- 字体渲染：依赖系统 freetype/harfbuzz；应用层用 cosmic-text/harfbuzz 做整形。

## 4. 国内镜像与网络适配

- 默认 APT 源提供镜像选择：清华 TUNA、中科大 USTC、阿里云、官方 Debian。
- HashWelcome 首启提供"网络检测 → 推荐镜像"（可 ping/HTTP 探测各镜像延迟）。
- Flatpak：默认 Flathub，可配置国内镜像（Phase 7）。
- 时间/区域：默认 `Asia/Shanghai`、24 小时制可选；NTP 用 systemd-timesyncd。
- 证书/代理：尊重系统代理设置；HashSettings 提供代理配置界面。

## 5. 中文帮助与内容

- 系统帮助：HashOS 文档站（Markdown → 静态站）中英双语；v1.0 至少覆盖安装、常见问题、软件安装。
- 软件推荐：HashStore 内置"国产/常用软件"中文推荐位（WPS、搜狗输入法备选、网易云音乐等按需评估授权与维护成本）。
- 词典/翻译：不预装在线词典；浏览器翻译插件走用户自选。

## 6. 本地化工程实践

- 字符串：禁止硬编码中文到代码；所有 UI 文案走 i18n key。
- 日期/数字/货币：用 `icu`/系统 locale，不自行格式化。
- 文件路径：遵循 XDG，不假设中文路径以外的特殊处理；测试需覆盖中文路径。
- 输入法与文件名：支持中文文件名全流程（HashFiles 显示、搜索、压缩）。

## 7. 验收要点（Phase 6）

- 全新安装默认中文界面；所有 HashOS 应用无未翻译英文残留（允许第三方应用自身语言）。
- 中文输入法在 Wayland 会话中可用，候选框跟随光标。
- 中文路径文件可正常创建/复制/压缩/搜索。
- 英文语言包完整可切换。
- APT 默认源在国内网络下可正常更新（QEMU 模拟 + 真实网络抽查）。
