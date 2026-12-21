# Skills Library

[English](README.md) | [한국어](README.ko.md) | [日本語](README.ja.md) | **简体中文**

一款把 Claude、Claude Code、Codex、Gemini CLI、Grok Build、Antigravity、Cursor、Windsurf 的**智能体技能（Skills）集中管理的桌面应用**。
把技能原件放在资料库里，按需安装到各处；修改后，已安装的副本会立即同步。

![演示：从 GitHub 地址导入技能，一键安装到所有智能体，比较被修改的副本并覆盖，再用 7 位代码分享](docs/screenshots/demo.gif)

## 下载

**[⬇ 下载最新版本](https://github.com/cheapbutsimilar/Skills-Library/releases/latest)** — 支持 **Windows 10/11（x64）** 和 **macOS 11 Big Sur 及以上（Apple Silicon 与 Intel）**。

| 平台 | 文件 | 安装方式 |
|---|---|---|
| Windows | `…_x64-setup.exe` | 运行安装程序 |
| macOS | `…_universal.dmg` | 打开后将 **Skills Library** 拖到 **应用程序** 文件夹 |

安装后，应用会自动检查更新，并在安装前询问您。安装程序由本仓库公开的 [发布工作流](.github/workflows/release.yml) 构建，
所有自动更新都会用应用的更新签名进行校验。

> **关于 Windows SmartScreen 警告** — 安装程序暂未使用付费代码签名证书，首次运行时 Windows 可能提示
> “Windows 已保护你的电脑”。点击 **更多信息 → 仍要运行** 即可。

> **关于 macOS Gatekeeper（“无法验证开发者”）** — 应用尚未经过 Apple 公证（notarization），首次打开可能会被拦截。
> 在 **应用程序** 文件夹中 **右键（或按住 Control 点按）Skills Library → 打开**，然后在弹出的对话框中再次点击 **打开**。只需操作一次。
> 如果提示应用 “已损坏，无法打开”，请在终端中清除下载隔离属性后重新打开：
>
> ```bash
> xattr -cr "/Applications/Skills Library.app"
> ```

## 功能

- **资料库** — 收集技能（包含 `SKILL.md` 的文件夹），通过搜索、标签和收藏进行整理。
- **随处安装** — 安装、更新或移除到 Claude Code、Codex、Gemini CLI、Grok Build、Antigravity、Cursor、Windsurf 以及任意项目文件夹；
  可以逐个安装，也可以**一键安装到所有已启用的智能体**。
  反过来也可以：**选一个安装位置，把资料库里的技能全部装进去** —— 在安装位置页面点 **安装到智能体**，
  或点某个智能体卡片上的 **安装 n 个**。只补上缺少的和有更新的，在安装位置被单独修改的副本不会被覆盖。
- **同步** — 安装时记录内容哈希，从而判断是资料库还是已安装副本发生了变化。
  开启自动同步（默认开启）后，资料库中的修改会立即同步到所有副本；在安装位置被单独修改的副本不会被覆盖。
- **先看差异再决定** — 当已安装副本处于“已在原处修改”或“双方都已修改”状态时，打开 **比较** 即可按文件、按行查看资料库原件与已安装副本的差异，
  并在同一界面选择导入或覆盖。
- **从 GitHub 导入** — 粘贴仓库或子文件夹地址（`https://github.com/owner/repo` 或 `…/tree/branch/path`），
  应用会下载其中包含 `SKILL.md` 的文件夹、进行校验并直接加入资料库。也支持文件夹、ZIP、`.skill` 文件和拖放。
- **导入与安装前的安全扫描** — 所有技能都会由应用内置的 [mcp-firewall](https://github.com/cheapbutsimilar/mcp-firewall) Rust 移植版（6 个引擎 · 65 条规则，无需 Node.js）
  进行静态扫描，并以 **SAFE / CAUTION / BLOCK** 和 0–100 风险分给出判定。详见[安全扫描](#安全扫描)。
- **用代码共享** — 选择部分技能或整个资料库并点击 **共享**，会得到一个像 `AB3K9MZ` 的 7 位代码和一个链接。
  在另一台电脑上把它粘贴到 **导入** 中，同样的技能就会加入那个资料库；校验与重复处理与 ZIP 导入相同。
  共享包最大 2 MB，30 天后自动过期。
- **编辑** — 可用表单（name・description・正文）或 `SKILL.md` 原文编辑，也能编辑脚本和参考文档。
  输入时实时检查规则（64 字符的小写连字符名称、1024 字符描述、禁止 XML 标签等）。
- **Claude 应用** — claude.ai 与 Claude 桌面端没有技能文件夹，需要上传 ZIP。一键生成 ZIP，资料库变化后会提醒你重新上传。
- **整理** — 对同名但内容不同的技能，选择一个版本统一到所有位置；旧版 Codex 位置（`~/.codex/skills`）中的技能会迁移到当前位置（`~/.agents/skills`）。
  不会合并内容，被替换的版本会备份到回收站。
- **安全** — 删除或覆盖的内容都会移到回收站文件夹，随时可以恢复。
- **随处搜索** — 按 <kbd>Ctrl+Alt+K</kbd>（macOS 上为 <kbd>⌥⌘K</kbd>）打开窗口并直接搜索。应用常驻托盘，发现新技能时会通知你。
- **英语与韩语界面** — 跟随系统语言，也可在 **General › Language** 中切换。

| 资料库 | 差异比较 |
|---|---|
| ![资料库](docs/screenshots/library.png) | ![差异](docs/screenshots/diff.png) |
| **安装到所有智能体** | **从链接或代码导入** |
| ![安装](docs/screenshots/skill-install.png) | ![导入](docs/screenshots/github-import.png) |
| **用 7 位代码分享** | **编辑技能** |
| ![分享](docs/screenshots/share.png) | ![编辑](docs/screenshots/skill-edit.png) |
| **主题** | **安装位置** |
| ![主题](docs/screenshots/look.png) | ![安装位置](docs/screenshots/targets.png) |

## 安装位置

| 智能体 | 用户级 | 项目级 |
|---|---|---|
| Claude Code | `~/.claude/skills` | `<project>/.claude/skills` |
| Codex | `~/.agents/skills` | `<project>/.agents/skills` |
| Codex（旧位置） | `$CODEX_HOME/skills`（默认 `~/.codex/skills`） | |
| Gemini CLI | `~/.gemini/skills` | `<project>/.gemini/skills` |
| Grok Build | `~/.grok/skills` | `<project>/.grok/skills` |
| Antigravity | `~/.gemini/antigravity/skills` | `<project>/.agent/skills` |
| Cursor | `~/.cursor/skills` | `<project>/.cursor/skills` |
| Windsurf | `~/.codeium/windsurf/skills` | `<project>/.windsurf/skills` |
| Claude 应用 | 上传 ZIP（设置 › 功能 › 技能） | |

首次启动时，若检测到对应智能体的配置文件夹，会自动启用该位置。路径不同时，可在应用的 **Locations › Change path** 中调整。

## 技能健康报告 (Skill Health Report)

*这个技能值得吗？* **Skill health** 页面用每个技能的两个数字来回答，两者都只在本机计算。

- **上下文固定成本（估算）** — 代理在每次会话中都会预先加载所有已安装技能的 `name` 和完整的 `description`。
  应用把这部分大小估算为 token 数。它不是真实的分词器，而是一个偏保守（偏多）的简单公式：
  每个技能 `向上取整(ASCII 字符 × 0.25 + 其他非 ASCII × 1 + CJK × 1.5 + 表情符号 × 2) + 4`。由该公式得出的数字都会标注 **估算 (est.)**。
  会显示已安装技能的合计、整个库的合计，以及每个安装位置的数值。
- **实际触发次数** — 从 Claude Code 的本地会话日志（`~/.claude/projects/**/*.jsonl`）读取每个技能最近 30 天、90 天的触发次数
  和最后一次使用时间。日志只读，不会修改，也不会发送到任何地方。
  没有日志或无法读取时，显示为 **未测量 (not measured)** — 这与 0 次不同。
  目前只读取 Claude Code 的日志，因此只安装在其他代理中的技能同样显示为 *未测量*。
  Claude Code 会删除旧日志，所以 90 天的数字只反映仍保留在磁盘上的那段时间（页面会显示还保留了多少天）。
- **死技能** — 安装在已启用的位置、存在时间超过判定周期、且在该周期内一次也没有被触发的技能（默认 30 天，可选 60 或 90 天）。
  概览顶部会显示摘要：每次会话的上下文（估算）· 最近 30 天触发次数 · 死技能数量 · 归档后可节省的 token。
- **一键归档，随时恢复** — 归档只是把技能 **移动** 到库文件夹内的 `_archive/<名称>/`，不会删除任何内容。
  由本应用安装且之后未被修改的副本会移到回收站；在安装位置被单独修改过的副本保持不动（并告知留在了哪里）。
  **恢复** 会把技能移回库中，并重新安装到之前移除的位置，不会覆盖其他内容。
- **臃肿的 description** — 超过阈值（默认 1024 个字符）的 description 会给出压缩建议：只保留第一句和“何时使用”句子的草稿。
  这只是建议 — 应用不会替你修改文件。

页面中的表格可按固定成本、30 天／90 天触发次数、最后触发时间或状态排序。
估算公式、日志格式和限制见 [docs/SKILL-HEALTH.md](docs/SKILL-HEALTH.md)（韩语）。

## 安全扫描

技能是智能体会照做的指令和脚本，所以在它们到达智能体之前，应用会先检查一遍。
扫描器是把 [mcp-firewall](https://github.com/cheapbutsimilar/mcp-firewall) v0.1.0 移植为 Rust 并编译进应用的版本：无需额外安装，不会执行技能中的任何内容，
文件内容也不会离开你的电脑（仅在从 GitHub 导入时向 GitHub API 查询仓库的公开信息）。

- **6 个引擎，65 条规则** — 提示注入与隐藏指令、混淆、安装钩子与供应链、数据外泄、Shell 执行与沙箱逃逸，
  以及信任信号（仓库年龄、Star、许可证等 — 从 GitHub 导入时）。
- **判定** — 风险分 0–100：**SAFE**（0–9）、**CAUTION**（10–49）、**BLOCK**（50–100）。只要出现一条严重（critical）发现就是 BLOCK。
  未能读完全部内容的扫描（超过 2 MB 的文件、超过 5,000 个文件 / 80 MB、无法读取的文件）不会判定为 SAFE。
- **导入关卡** — GitHub 地址、文件夹、ZIP / `.skill`、单个 `.md` 文件、拖放以及共享代码，都会在保存之前扫描。
  SAFE 直接导入。CAUTION 会显示发现的内容并等待你确认。
  BLOCK 默认不导入，并显示依据（文件 · 行 · 规则 ID · 说明）；仍要导入时，需要勾选复选框明确确认。
- **安装关卡** — 把最近一次扫描为 BLOCK 的技能安装到智能体（或导出为 Claude 应用用的 ZIP）时，会先显示同样的警告和复选框。
  批量安装、全部更新和自动同步会跳过 BLOCK 技能，并告诉你是哪些。
- **徽章与依据** — 技能卡片和技能页面会显示判定与分数。点击即可查看每条发现的规则、文件与行、命中的内容、
  为什么危险以及如何处理；修改后可点击 **Rescan** 重新扫描。内容发生变化的技能会在后台重新扫描。

原本就在电脑上的技能（首次启动时的导入、从安装位置导入、拉取被修改的副本）不会被拦下，而是在导入后立即扫描并显示徽章。
静态扫描能降低风险，但并不是保证 — 安装之前仍请自己看一遍。

## 开发

需要：Rust（stable）、Node 22；Linux 上还需要 Tauri 系统库
（`libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev`）。

```bash
npm install
```

```bash
npm run preview        # 使用模拟数据的浏览器预览 → http://127.0.0.1:5199
```

```bash
npm run dev            # 运行真实应用
```

```bash
npm test               # cargo test --workspace
```

```bash
npm run lint           # clippy + UI 检查
```

更多结构说明与发布流程请参阅 [英文 README](README.md) 和 [docs/RELEASE.md](docs/RELEASE.md)。

## 许可证

MIT

智能体图标来自 [LobeHub Icons](https://github.com/lobehub/lobe-icons)（MIT）。商标归 Anthropic、OpenAI、Google、xAI、Anysphere、Cognition 所有，仅用于标识对应的智能体。

## 姊妹项目

**[Agent-Meter](https://github.com/cheapbutsimilar/Agent-Meter)** — 一款显示 AI 编程智能体已用量与剩余量的桌面小组件。
