# HashOS 旧代码归档与新项目初始化方案（T0.8）

- 任务编号：T0.8
- 日期：2027-01-01
- 状态：方案，待负责人批准；**本轮未执行任何删除、覆盖、强推或历史改写**
- 编号说明：文中“T1.1”指旧 Phase 1 构建任务（已重命名为 `LEGACY-PHASE1-01`），与当前 T1 阶段任务编号不同；Git 历史提交信息中的旧编号保留不变。

## 1. 现状审计

- 仓库：`Eternity-Sky/HashOS`（public），创建于 2026-12-26。
- 分支：仅 `main`，未保护；HEAD = `66f468190f1f418405f6abb0b78790c3956d9d7a`。
- 历史：共 3 次提交，全部由 Devin 机器人提交：
  1. `9fecfb3` docs: Phase 0 architecture design v1.0（10 份架构文档 + README + AGENTS）
  2. `df18811` chore: Phase 1 T1.1 repo scaffolding and CI（rust workspace + hash-theme + ci.yml）
  3. `66f4681` docs: record CI success result in T1.1 report
- 标签：无。
- 代码：只有 `hash-theme` 最小库（零第三方依赖），没有旧版桌面实现、没有构建产物、没有旧 ISO 配置。
- CI：`ci.yml` 两次运行均为 success（已通过 GitHub API 核实）。
- 结论：**不存在需要归档的“旧代码实现”**。需要保留的是 Phase 0 架构文档、T1.1 脚手架和全部 Git 历史。

## 2. 归档方案（保留为主，不删除）

1. **完整保留现有历史**：不重写历史，不 force push，不删除任何已有文件。
2. **打归档标签（可选）**：在 `66f4681` 创建 annotated tag `archive/pre-launch-2026-12`，作为“正式启动前基线”的永久指针。
3. **旧文档就地保留**：`docs/architecture/`、`docs/reports/` 原样保留。被新决策取代的文档不删除，在文件头加“已被 XXX 取代”的说明，内容以最新版本为准。
4. **归档报告**：旧的 `docs/reports/2026-12-26-*.md` 保留为历史记录；新报告从 `2027-01-01` 起按任务编号命名。
5. **如未来出现旧实现代码**：在 `archive/legacy-<date>` 分支或 `legacy/` 目录保留，不在 main 上直接清理。

## 3. 新项目初始化方案（不覆盖 main）

1. **分支策略**：从 `main` 切出新分支 `reboot/v1.0`，Phase 0 剩余任务（T0.4–T0.7）和新文档先提交到该分支；每个任务单独 commit，经审阅后以 PR 合入 `main`。
2. **main 保护**：建议启用分支保护：禁止 force push、禁止直接推送（或至少要求 CI 通过）。此操作需负责人批准后执行。
3. **仓库元数据**：补充仓库描述、topics；许可证待负责人确认后补 `LICENSE`（当前 Cargo 声明 GPL-3.0-or-later，但仓库无 LICENSE 文件）。
4. **CI 基线**：沿用现有 `ci.yml`；后续按 Phase 1 计划新增 `packages.yml` / `iso.yml` / `qemu-test.yml`，每个 workflow 独立提交。
5. **文档基线**：本方案批准后，按 T0.4 修订架构文档（补“标准模式/轻量模式”、修正 GPG 私钥方案、更新 README 阶段状态）。
6. **本地环境**：Windows 本地只做编辑与轻量检查；ISO/chroot/QEMU 一律在 GitHub Actions 执行（沿用 AGENTS.md）。

## 4. 回滚

- `main` 在批准确认前保持在 `66f4681` 不动。
- 如新分支方案失败，删除 `reboot/v1.0` 即可完全回到当前状态；标签 `archive/pre-launch-2026-12` 提供只读基线。

## 5. 执行边界（本轮不做）

- 不删除任何文件或分支。
- 不 force push，不改写历史。
- 不直接推送或覆盖 `main`。
- 不改 GitHub 仓库设置（保护、可见性、描述）。
- 不打标签、不建分支（等批准）。

## 6. 需要批准

1. 是否同意“保留全部历史 + 可选归档标签”的方案。
2. 是否同意使用 `reboot/v1.0` 分支推进 Phase 0 剩余任务，再以 PR 合入 `main`。
3. 是否启用 `main` 分支保护。
4. 许可证选择（GPL-3.0-or-later 或其它）并补 LICENSE。
