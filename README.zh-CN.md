<div align="center">

# Skills Library

**把所有智能体技能放在一处 — 并且应用自带安全守门人。**

[![Built-in Security Gatekeeper — mcp-firewall · native Rust engine](https://img.shields.io/badge/Built--in%20Security%20Gatekeeper-mcp--firewall%20%C2%B7%20native%20Rust%20engine-7C6BFF?style=for-the-badge&labelColor=18181B)](#安全守门人)

[![6 个引擎 — 65 条规则](https://img.shields.io/badge/6%20%E4%B8%AA%E5%BC%95%E6%93%8E-65%20%E6%9D%A1%E8%A7%84%E5%88%99-10B981?style=for-the-badge&labelColor=18181B)](#安全守门人)
[![零执行 — 离线 · 无需 Node.js](https://img.shields.io/badge/%E9%9B%B6%E6%89%A7%E8%A1%8C-%E7%A6%BB%E7%BA%BF%20%C2%B7%20%E6%97%A0%E9%9C%80%20Node.js-7C6BFF?style=for-the-badge&labelColor=18181B)](#安全守门人)
[![判定 — SAFE 0–9 · CAUTION 10–49 · BLOCK 50–100](https://img.shields.io/badge/%E5%88%A4%E5%AE%9A-SAFE%200%E2%80%939%20%C2%B7%20CAUTION%2010%E2%80%9349%20%C2%B7%20BLOCK%2050%E2%80%93100-FF453A?style=for-the-badge&labelColor=18181B)](#安全守门人)

一款把 Claude、Claude Code、Codex、Gemini CLI、Grok Build、Antigravity、Cursor、Windsurf 的**智能体技能（Skills）集中管理的桌面应用**。
把技能原件放在资料库里，按需安装到各处；修改后，已安装的副本会立即同步。

[English](README.md) | [한국어](README.ko.md) | [日本語](README.ja.md) | **简体中文**

</div>


## 安全守门人

**内置安全守门人（Built-in Security Gatekeeper）— 由 [`mcp-firewall`](https://github.com/cheapbutsimilar/mcp-firewall) 原生 Rust 引擎驱动。**

扫描器是把 `mcp-firewall` v0.1.0 移植为 Rust 并编译进应用（`crates/core/src/security`）的版本 — 无需 Node.js、无需外部运行时，也无需额外安装。
它是不执行任何内容的**零执行（zero-execution）、离线**预检：**6 个引擎 · 65 条规则**（移植自 mcp-firewall 的 62 条规则 + Skills-Library 自有的 3 条规则）会在技能接近智能体之前先检查一遍。

![内置安全守门人 — SAFE 0 的导入直接进入资料库，而藏有提示注入和凭据窃取的技能被 BLOCK 100 拦下并显示完整依据报告](docs/assets/hero-security-gate.gif)

技能是智能体会照做的指令和脚本，所以在它们到达智能体之前，应用会先检查一遍。
不会执行技能中的任何内容，文件内容也不会离开你的电脑（仅在从 GitHub 导入时向 GitHub API 查询仓库的公开信息）。

| 每张技能卡片上的判定徽章 | 安全扫描报告 — SAFE 0 / 100 |
|---|---|
| ![带有 SAFE 0、CAUTION 35 和 BLOCK 100 徽章的资料库卡片](docs/screenshots/security-badges.png) | ![显示引擎标签和规则数量的 SAFE 0 扫描报告](docs/screenshots/security-report-safe.png) |
| **CAUTION — 带文件、行、规则 ID 和处理建议的发现** | **CAUTION 导入关卡 — 确认后再导入** |
| ![检出管道执行和可疑外发目标的 CAUTION 35 报告](docs/screenshots/security-report-caution.png) | ![要求确认 CAUTION 技能的导入对话框](docs/screenshots/security-import-caution.png) |
| **BLOCK 导入关卡 — 拦截并显示依据** | **被拦下的安装关卡 — 必须勾选确认** |
| ![检出指令覆盖和凭据访问的 BLOCK 100 导入关卡](docs/screenshots/security-import-block.png) | ![带依据和确认复选框的安装关卡](docs/screenshots/security-install-block.png) |

### 可选的第二阶段 — NVIDIA SkillSpector 深度扫描

除内置的 Rust 扫描外，如果安装了外部的 [NVIDIA SkillSpector](https://github.com/NVIDIA/SkillSpector) CLI，安全报告和技能页面会显示 **Deep Scan (SkillSpector)** 按钮。它不随应用附带，只有点击时才会运行；没有检测到 CLI 时，按钮会复制安装命令。

```bash
uv tool install --python 3.13 skillspector
```

请在 CLI 中配置 AI 提供商和 API 密钥。根据该配置，SkillSpector 可能会把技能内容发送到外部 AI 服务。其结果（0–100 风险分、严重程度、发现列表）显示在内置报告上方，作为**独立结果**，不会改变内置的 SAFE / CAUTION / BLOCK 判定或徽章分数。扫描超过 30 秒会被中止。

| 与内置判定分开显示的深度扫描（SkillSpector）结果 |
|---|
| ![在内置 mcp-firewall CAUTION 35 报告上方单独显示 SkillSpector 深度扫描结果（风险分 77/100、高、1 条发现）的安全扫描界面](docs/screenshots/skillspector-deep-scan.png) |

### 六个检测引擎，65 条规则

| 引擎 | 规则 | 检测什么 |
|---|---:|---|
| 提示注入与隐藏指令 | 12 | 覆盖指令、伪造系统提示词、要求对用户隐瞒、指示访问凭据、藏在注释、标记、不可见字符或双向控制字符中的文字，以及 MCP 工具描述投毒（`PI-012`） |
| 混淆 | 10 | 动态代码执行、编码／解码后的载荷、内嵌可执行文件、藏在转义或空白后的代码 |
| 安装钩子与供应链 | 14 | npm 安装钩子、`setup.py` 安装时执行、把下载内容直接交给 Shell、危险 CI 工作流、错字抢注、来自注册表外的依赖和依赖源重定向（`SC-014`） |
| 数据外泄 | 4 | 凭据存储、可疑外发目标（Webhook、隧道、粘贴站点、原始 IP）以及凭据到外发的链路 |
| Shell 执行与沙箱逃逸 | 11 | 进程执行、大范围文件访问、破坏性命令、持久化、反弹 Shell、提权与沙箱逃逸、权限要求过高（`SE-011`） |
| 信任信号 | 14 | 仓库年龄、Star、提交历史、许可证、Fork、npm/PyPI 声誉 — 仅在能获取 GitHub／注册表信息时检查，本地文件跳过 |
| **合计** | **65** | |

62 条规则直接移植自 `mcp-firewall` v0.1.0，Skills-Library 自有的 3 条规则是：

- `PI-012` **MCP 工具描述投毒**（高）— 工具描述中隐藏的指令，可能在调用前悄悄操纵智能体。
- `SC-014` **依赖源重定向**（中）— 覆盖包注册表（`--index-url`、`--registry`）以及直接的 Git 依赖。
- `SE-011` **权限要求过高**（中）— 要求管理员（root）权限或访问整个主目录／根目录。

### 判定与评分

| 判定 | 分数 | 含义 | 应用的处理 |
|---|---|---|---|
| **SAFE** | 0–9 | 没有中等及以上的发现 | 直接加入资料库 |
| **CAUTION** | 10–49 | 有值得查看的发现，或未能读完全部内容 | 显示每条发现，等待选择 **不导入** 或 **确认后导入** |
| **BLOCK** | 50–100 | 出现严重（critical）发现，或达到 50 分 | 默认拦截 — 仍要导入或安装时必须勾选复选框明确确认 |

每条发现按严重程度加权：**严重 50 · 高 25 · 中 10 · 低 3 · 信息 0**。
只要有一条严重发现就是 BLOCK，中等及以上的发现至少是 CAUTION。同一规则多次命中时，每次额外加 25%，最多加到该规则权重的两倍。
信任信号最多只加 20 分，因此单靠它不会变成 BLOCK。
未能读完全部内容的扫描（超过 2 MB 的文件、超过 5,000 个文件 / 80 MB、无法读取的文件）不会判定为 SAFE。

### 导入关卡、安装关卡与依据

- **导入关卡** — GitHub 地址、文件夹、ZIP / `.skill`、单个 `.md` 文件、拖放和共享代码都会在保存之前扫描：
  **SAFE** 直接导入，**CAUTION** 显示发现并等待确认，**BLOCK** 默认拦截并显示依据（文件 · 行 · 规则 ID · 原因 · 修复方法）；仍要导入时必须勾选复选框。
- **安装关卡** — 把最近一次扫描为 BLOCK 的技能安装到智能体（或导出为 Claude 应用用的 ZIP）时，会先显示同样的警告和复选框。
  批量安装、全部更新和自动同步会跳过 BLOCK 技能，并告诉你是哪些。
- **徽章与依据** — 技能卡片和技能页面会显示判定与分数。点击即可查看每条发现的规则、文件与行、命中的内容、为什么危险以及如何修复；修改后可点击 **Rescan** 重新扫描。内容发生变化的技能会在后台重新扫描。

原本就在电脑上的技能（首次启动时的导入、从安装位置导入、拉取被修改的副本）不会被拦下，而是在导入后立即扫描并显示徽章。
静态扫描能降低风险，但并不是保证 — 安装之前仍请自己看一遍。

`cargo test --workspace` 会运行随引擎一起移植的上游规则用例与测试样本（`crates/core/tests/fixtures/mcp-firewall` — 只被读取的无害样例）。

## 下载

**[⬇ 下载最新版本](https://github.com/cheapbutsimilar/Skills-Library/releases/latest)** — 支持 **Windows 10/11（x64）** 和 **macOS 11 Big Sur 及以上（Apple Silicon 与 Intel）**。

| 平台 | 文件 | 安装方式 |
|---|---|---|
| Windows | `…_x64-setup.exe` | 运行安装程序 |
| macOS | `…_universal.dmg` | 打开后将 **Skills Library** 拖到 **应用程序** 文件夹 |

安装后，应用会自动检查更新，并在安装前询问您。安装程序由本仓库公开的 [发布工作流](.github/workflows/release.yml) 构建，
所有自动更新都会用应用的更新签名进行校验。

### 补丁说明与更新提示

发现新版本时，应用会在安装前显示更新说明。点 **Update now** 即安装并重启，点 **Later** 则不安装并关闭提示。以前的版本可以在 **General › Patch Notes** 中按时间倒序查看（来自 GitHub Releases）。

| General › Patch Notes — 以前版本的更新说明 |
|---|
| ![展开 v0.1.42 的更新说明、下方折叠 v0.1.41 的 Patch Notes 对话框](docs/screenshots/patch-notes.png) |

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
  应用会下载其中包含 `SKILL.md` 的文件夹、进行校验并直接加入资料库。也支持文件夹、ZIP、`.skill` 文件和单个 `.md` 文件以及拖放。
  首次启动时，会把已经安装的技能复制到资料库（原件保持不变）。
- **导入与安装前的安全守门人** — 所有技能都会由应用内置的 **[mcp-firewall](https://github.com/cheapbutsimilar/mcp-firewall) Rust 移植版**
  （6 个引擎 · 65 条规则，零执行 · 离线，无需 Node.js）进行静态扫描，并以 **SAFE / CAUTION / BLOCK** 和 0–100 风险分给出判定。如果安装了 NVIDIA 的 `skillspector` CLI，还可以用 **Deep Scan (SkillSpector)** 单独查看 AI 辅助的第二阶段扫描结果。详见[安全守门人](#安全守门人)。
- **更新前查看更新说明** — 发现新版本时，应用会在安装前显示更新说明和 **Update now** / **Later**；以前的版本可在 **General › Patch Notes** 查看。详见[补丁说明与更新提示](#补丁说明与更新提示)。
- **多选与批量删除** — 勾选卡片上的复选框，或在资料库网格中拖出选择框（Shift 追加，Ctrl/⌘ 切换）来选中多个技能，再经过确认对话框一次性删除。详见[多选、拖拽框与回收站](#多选拖拽框与回收站)。
- **回收站与一键恢复** — 删除的技能会移到 **回收站 (n)** 标签页，在那里可以一键恢复或永久删除。默认保留已安装的副本和符号链接。详见[多选、拖拽框与回收站](#多选拖拽框与回收站)。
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

![演示：从 GitHub 地址导入技能，一键安装到所有智能体，比较被修改的副本并覆盖，再用 7 位代码分享](docs/screenshots/demo.gif)

| 资料库 | 差异比较 |
|---|---|
| ![资料库](docs/screenshots/library.png) | ![差异](docs/screenshots/diff.png) |
| **安装到所有智能体** | **从链接或代码导入** |
| ![安装](docs/screenshots/skill-install.png) | ![导入](docs/screenshots/github-import.png) |
| **用 7 位代码分享** | **编辑技能** |
| ![分享](docs/screenshots/share.png) | ![编辑](docs/screenshots/skill-edit.png) |
| **主题** | **安装位置** |
| ![主题](docs/screenshots/look.png) | ![安装位置](docs/screenshots/targets.png) |

## 多选、拖拽框与回收站

![在四张技能卡片上拖出紫色选择框，经过“将 4 个技能移到回收站？”确认对话框后移入回收站，再在回收站 (4) 标签页中恢复其中一个技能](docs/assets/library-multi-trash.gif)

| 用拖拽框或复选框选择卡片 | 回收站 (n) — 恢复或永久删除 |
|---|---|
| ![选中四张技能卡片并显示选择栏](docs/screenshots/select-bar.png) | ![回收站标签页列出被删除的技能与恢复、永久删除操作](docs/screenshots/trash.png) |

- **拖框选择或勾选** — 在资料库网格的空白处拖动，选择框碰到的卡片都会被选中（Shift 追加，Ctrl/⌘ 切换）。
  也可以勾选卡片上的复选框，或按住 Shift 点击选择范围。选择进行中时，普通点击卡片不会打开它，而是切换选中状态。
- **选择栏** — 资料库底部显示 **已选 n 个 · 全选 · 取消选择 · 删除**。
- **确认后批量删除** — 点击 **删除** 后会弹出列出技能名称的 *“将 n 个技能移到回收站？”* 确认对话框，
  还可勾选同时从已启用的应用中移除由本工具安装且未修改的副本。技能不会被抹掉，而是移到回收站，并用提示条告诉你位置。
- **回收站标签页** — **回收站 (n)** 筛选会列出每个已删除的技能及其删除时间。**恢复** 一键把技能放回资料库，**永久删除**（或 **清空回收站**）会不可逆地删除原件和回收站记录。
  如果资料库中已有同名技能，恢复不会覆盖，而是提示你先改名再恢复。
- **线条效果** — 被选中的卡片会显示紫色边框和柔和光环（`#7C6BFF`），选择期间复选框始终可见，能一眼看清将要移动哪些技能。

## 一键同步与技能健康

![打开一个技能，点击“安装到全部 7 个位置”，Claude Code、Codex、Gemini CLI、Grok Build、Antigravity、Cursor、Windsurf 全部变为“最新”，随后查看技能健康报告](docs/assets/one-click-sync.gif)

| 一键安装到全部 7 个位置 | 技能健康报告 |
|---|---|
| ![点击“安装到全部 7 个位置”后所有安装位置都变为最新的技能页面](docs/screenshots/skill-install-all.png) | ![显示上下文固定成本、调用次数、闲置技能和描述精简建议的技能健康报告](docs/screenshots/health.png) |

- **安装到全部 n 个位置** — 技能的 **安装** 标签页会统计已启用但未安装或有更新的位置数量，一键装到所有位置。
  每一行从 **未安装** 变为 **最新**，并用提示条告知安装到了哪些智能体。
- **一个原件，多个智能体** — 同一个技能进入 Claude Code（`~/.claude/skills`）、Codex（`~/.agents/skills`）、Gemini CLI、Grok Build、Antigravity、Cursor、Windsurf，之后的修改通过自动同步传到每份副本。
- **再看它的成本** — **技能健康** 页面汇总已安装技能每次会话占用的固定上下文成本（估算）、从 Claude Code 日志读取的真实触发次数、死技能和臃肿的 description；没有价值的技能可以归档，还能随时恢复。详情见[技能健康报告](#技能健康报告-skill-health-report)。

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

## 致谢

**制作工具** — `Pickle` · `OpenAI Codex`

**安全引擎与参考**

- [`mcp-firewall`](https://github.com/cheapbutsimilar/mcp-firewall) — 内置 62 条 Rust 安全规则的原始来源。
- [NVIDIA SkillSpector](https://github.com/NVIDIA/SkillSpector)（Apache 2.0）— 可选的 Deep Scan CLI 集成与额外安全规则的参考。
