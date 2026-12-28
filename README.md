<div align="center">

# Skills Library

**Every agent skill in one place — with a security gatekeeper built right into the app.**

[![Built-in Security Gatekeeper — mcp-firewall · native Rust engine](https://img.shields.io/badge/Built--in%20Security%20Gatekeeper-mcp--firewall%20%C2%B7%20native%20Rust%20engine-7C6BFF?style=for-the-badge&labelColor=18181B)](#security-gatekeeper)

[![6 engines — 65 rules](https://img.shields.io/badge/6%20engines-65%20rules-10B981?style=for-the-badge&labelColor=18181B)](#security-gatekeeper)
[![zero-execution — offline · no Node.js](https://img.shields.io/badge/zero--execution-offline%20%C2%B7%20no%20Node.js-7C6BFF?style=for-the-badge&labelColor=18181B)](#security-gatekeeper)
[![verdicts — SAFE 0–9 · CAUTION 10–49 · BLOCK 50–100](https://img.shields.io/badge/verdicts-SAFE%200%E2%80%939%20%C2%B7%20CAUTION%2010%E2%80%9349%20%C2%B7%20BLOCK%2050%E2%80%93100-FF453A?style=for-the-badge&labelColor=18181B)](#security-gatekeeper)

A desktop app that keeps all your **agent skills in one place** — for Claude, Claude Code, Codex, Gemini CLI, Grok Build, Antigravity, Cursor and Windsurf.
Keep the originals in a library, install them wherever you need them, and every edit flows to the installed copies.

**English** | [한국어](README.ko.md) | [日本語](README.ja.md) | [简体中文](README.zh-CN.md)

</div>


## Overview

<p align="center"><img src="docs/assets/hero-overview.gif" width="860" alt="Full demo: search and pick skills in the library, a GitHub import hiding a prompt injection is held back as BLOCK 100, and Install to all 7 flips every agent to Up to date" /></p>

One calm tour of the core flow — every frame is the real dashboard:

1. **Library** — search, drag-select and open a skill → [Search, edit and files](#search-edit-and-files)
2. **Security gate** — a GitHub import that hides a prompt injection and credential theft is held back as **BLOCK 100** with the full evidence report → [Security Gatekeeper](#security-gatekeeper)
3. **One-click sync** — **Install to all 7** puts the skill into Claude Code, Codex, Gemini CLI, Grok Build, Antigravity, Cursor and Windsurf at once → [One-click sync & Skill Health](#one-click-sync--skill-health)

## Security Gatekeeper

**Built-in Security Gatekeeper — powered by [`mcp-firewall`](https://github.com/cheapbutsimilar/mcp-firewall), native Rust engine.**

The scanner is a Rust port of `mcp-firewall` v0.1.0 compiled straight into the app (`crates/core/src/security`) — no Node.js, no external runtime, nothing extra to install.
It is a **zero-execution, offline** pre-flight check: **6 engines · 65 rules** (62 ported from mcp-firewall plus 3 Skills-Library rules) inspect every skill before it gets near an agent.

<p align="center"><img src="docs/assets/hero-security-gate.gif" width="860" alt="Built-in security gatekeeper — a SAFE 0 import goes straight in, while a skill hiding a prompt injection and credential theft is held back as BLOCK 100 with the full evidence report" /></p>

Skills are instructions and scripts an agent will follow, so the app checks them before they get near one.
Nothing in the skill is executed, and no file content leaves your computer (a GitHub import only asks the GitHub API for the repository's public metadata).

**Verdict badges on every skill card**

<p align="center"><img src="docs/screenshots/security-badges.png" width="860" alt="Library cards with SAFE 0, CAUTION 35 and BLOCK 100 badges" /></p>

**Security scan report — SAFE 0 / 100**

<p align="center"><img src="docs/screenshots/security-report-safe.png" width="860" alt="SAFE 0 security scan report with engine chips and rule count" /></p>

**CAUTION — findings with file, line, rule ID and fix**

<p align="center"><img src="docs/screenshots/security-report-caution.png" width="860" alt="CAUTION 35 report showing pipe-to-shell and suspicious egress findings" /></p>

**CAUTION import gate — review before importing**

<p align="center"><img src="docs/screenshots/security-import-caution.png" width="860" alt="Import dialog asking to confirm a CAUTION skill" /></p>

**BLOCK import gate — held back with evidence**

<p align="center"><img src="docs/screenshots/security-import-block.png" width="860" alt="BLOCK 100 import gate with instruction override and credential access findings" /></p>

**Blocked install gate — explicit checkbox required**

<p align="center"><img src="docs/screenshots/security-install-block.png" width="860" alt="Blocked install gate with evidence and confirmation checkbox" /></p>

### Optional second stage — Deep Scan with SkillSpector

Next to the built-in Rust scan, the security report and skill page can run an optional second, AI-assisted scan with the external [NVIDIA SkillSpector](https://github.com/NVIDIA/SkillSpector) CLI. Nothing is bundled and nothing runs unless you ask for it: when `skillspector` is on your PATH (or in `~/.local/bin`), the app shows **Deep Scan (SkillSpector)**; when it is not found, the button copies the install command instead.

```bash
uv tool install --python 3.13 skillspector
```

Configure the CLI's AI provider and API key in its own settings. Depending on that configuration, SkillSpector may send skill content to an external AI service. Its result — risk score out of 100, severity and findings — is shown above the built-in report as a **separate** result; it never changes the built-in SAFE / CAUTION / BLOCK verdict or scan badge. A scan that runs longer than 30 seconds is stopped.

**Deep Scan (SkillSpector) result — shown beside, not mixed into, the built-in verdict**

<p align="center"><img src="docs/screenshots/skillspector-deep-scan.png" width="860" alt="Security scan with a SkillSpector Deep Scan result (risk score 77/100, High, one finding) above the built-in mcp-firewall CAUTION 35 report" /></p>

### Six engines, 65 rules

| Engine | Rules | What it looks for |
|---|---:|---|
| Prompt injection & hidden instructions | 12 | Instruction overrides, fake system prompts, concealment and credential-access instructions, text hidden in comments, markup, invisible or bidirectional characters, and MCP tool poisoning (`PI-012`) |
| Obfuscation | 10 | Dynamic code execution, encoded or decoded payloads, embedded executables and code hidden behind escapes or whitespace |
| Install hooks & supply chain | 14 | npm install hooks, `setup.py` install-time code, pipe-to-shell downloads, dangerous CI workflows, typosquatting, dependencies from outside the registry and dependency source redirection (`SC-014`) |
| Exfiltration | 4 | Credential stores, suspicious egress destinations (webhooks, tunnels, paste sites, raw IPs) and credential-to-egress chains |
| Shell execution & sandbox escape | 11 | Process execution, broad filesystem access, destructive commands, persistence, reverse shells, sandbox escape and excessive permissions (`SE-011`) |
| Trust signals | 14 | Repository age, stars, commit history, license, forks and npm/PyPI reputation — GitHub and registry metadata only; skipped for local files |
| **Total** | **65** | |

The 62 upstream rules are ported from `mcp-firewall` v0.1.0, with some adjustments; the 3 Skills-Library rules are:

- `PI-012` **MCP tool poisoning** (High) — hidden directives in tool descriptions that could steer the agent before a call.
- `SC-014` **Dependency source redirection** (Medium) — package registry overrides (`--index-url`, `--registry`) and direct Git dependencies.
- `SE-011` **Excessive permissions** (Medium) — requests for admin/root privileges or broad access to the home or root directory.

### Verdicts and scoring

| Verdict | Score | Meaning | What the app does |
|---|---|---|---|
| **SAFE** | 0–9 | No medium-or-higher finding | Added to the library straight away |
| **CAUTION** | 10–49 | Findings worth a look, or a scan that could not read everything | Shows every finding and waits for **Don't import** or **Import after review** |
| **BLOCK** | 50–100 | A critical finding, or 50 points and above | Held back by default — importing or installing anyway needs an explicit checkbox |

Each finding adds a severity weight: **Critical 50 · High 25 · Medium 10 · Low 3 · Info 0**.
Any critical finding is a BLOCK, and any medium-or-higher finding is at least a CAUTION. A repeated rule adds 25% per extra hit, up to twice its weight.
Trust signals are capped at 20 points, so on their own they can never turn a scan into a BLOCK.
A scan that could not read everything (a file over 2 MB, more than 5,000 files / 80 MB, an unreadable file) is never SAFE.

### Import gate, install gate and evidence

- **Import gate** — GitHub URLs, folders, ZIP / `.skill` files, single `.md` files, drag and drop and share codes are scanned
  before anything is saved: **SAFE** goes straight in, **CAUTION** shows the findings and waits for you to confirm,
  and **BLOCK** is held back by default with the evidence (file · line · rule ID · why · fix) — importing anyway takes an explicit checkbox.
- **Install gate** — installing a skill whose last scan is BLOCK (to an agent, or as a ZIP for the Claude app) shows the same
  warning and checkbox first. Bulk install, *apply all updates* and auto sync skip BLOCK skills and tell you which ones.
- **Badges and evidence** — every skill card and skill page shows the verdict and score. Click it to see each finding
  (rule, file and line, the matched text, why it matters, how to fix it) and press **Rescan** after editing.
  Skills are rescanned in the background whenever their content changes.

Skills that were already on your machine (the first-launch import, importing from an install location, pulling an edited copy)
are not held back; they are scanned right afterwards and get a badge. A static scan lowers risk but is not a guarantee — still read what you install.

`cargo test --workspace` runs the upstream rule cases and fixtures, ported with the engine
(`crates/core/tests/fixtures/mcp-firewall` — inert samples that are only ever read).

## Download

**[⬇ Download the latest release](https://github.com/cheapbutsimilar/Skills-Library/releases/latest)** — supported on **Windows 10/11 (x64)** and **macOS 11 Big Sur or later (Apple Silicon and Intel)**.

| Platform | File | Install |
|---|---|---|
| Windows | `…_x64-setup.exe` | Run the installer |
| macOS | `…_universal.dmg` | Open it and drag **Skills Library** into **Applications** |

The app checks for updates automatically and asks before installing. Installers are built by the public
[release workflow](.github/workflows/release.yml) and every auto-update is verified with the app's update signature.

### Patch notes and update prompts

When a new version is available, the app shows its release notes before anything is installed — press **Update now** to install and restart, or **Later** to keep working without installing. Earlier releases stay readable under **General › Patch Notes** (fetched from GitHub Releases).

**Patch Notes — earlier releases from General settings**

<p align="center"><img src="docs/screenshots/patch-notes.png" width="860" alt="Patch Notes dialog listing v0.1.25 with its release notes and v0.1.24 collapsed below" /></p>

> **Windows SmartScreen warning** — the installer is not signed with a paid code-signing certificate yet, so Windows may show
> *“Windows protected your PC”* the first time. Click **More info → Run anyway**.

> **macOS Gatekeeper (“unidentified developer”)** — the app is not notarized by Apple yet, so the first launch may be blocked.
> In **Applications**, **right-click (or Control-click) Skills Library → Open**, then click **Open** in the dialog. You only need to do this once.
> If macOS says the app *“is damaged and can't be opened”*, clear the download quarantine flag in Terminal and open it again:
>
> ```bash
> xattr -cr "/Applications/Skills Library.app"
> ```

## Features

- **Library** — collect skills (folders containing a `SKILL.md`) and organize them with search, tags, favorites and your own categories.
- **Install everywhere** — install, update or remove a skill for Claude Code, Codex, Gemini CLI, Grok Build, Antigravity,
  Cursor, Windsurf and any project folder — one location at a time, or **all enabled agents in one click**.
  It goes the other way too: pick **one location and install the whole library** with **Install everything to an agent**
  (or the **Install n** button on an agent's card). It fills in what is missing or out of date and leaves copies you edited in place alone.
- **Sync** — content hashes are recorded at install time, so the app knows whether the library or the installed copy changed.
  With auto sync on (the default), edits in the library spread to every installed copy right away. Copies edited in place are left alone.
- **Diff before you choose** — when an installed copy differs from the library, open **Compare** to see a
  file-by-file, line-by-line diff between the library original and the installed copy, then update the library or revert the installed copy from the same view.
- **Import from GitHub** — paste a repository or folder URL (`https://github.com/owner/repo` or `…/tree/branch/path`).
  Every folder with a `SKILL.md` is downloaded, validated and added to the library. Folders, ZIP and `.skill` files work too, and so does a single `.md` file (missing frontmatter is filled in from the file name and first paragraph) —
  even by drag and drop. On first launch, skills that are already installed are copied into the library (originals untouched).
  The library header groups the import buttons under **Import**: **Folder**, **Markdown** (ZIP, `.skill` or `.md`), **JSON** (backup) and **Link / Code** (GitHub URL, share code or link).
- **Security Gatekeeper before import and install** — every skill is statically scanned by a **built-in Rust port of [mcp-firewall](https://github.com/cheapbutsimilar/mcp-firewall)**
  (6 engines · 65 rules, zero-execution, offline, no Node.js needed) and rated **SAFE / CAUTION / BLOCK** with a 0–100 risk score. If NVIDIA's `skillspector` CLI is installed, **Deep Scan (SkillSpector)** runs a second, AI-assisted scan on request and shows its report separately. See [Security Gatekeeper](#security-gatekeeper).
- **Patch notes before updates** — the app checks for updates and shows the release notes with **Update now** / **Later** before installing; earlier releases are under **General › Patch Notes**. See [Patch notes and update prompts](#patch-notes-and-update-prompts).
- **Multi-select and bulk delete** — tick a card's checkbox or drag a selection box across the grid (Shift adds, Ctrl/⌘ toggles), then delete the whole batch behind a confirmation dialog. See [Multi-select, drag box & Trash](#multi-select-drag-box--trash).
- **Trash with one-click restore** — anything deleted moves to the **Trash (n)** tab, where each skill can be restored with one click or deleted permanently. Installed copies and symlinks are kept by default. See [Multi-select, drag box & Trash](#multi-select-drag-box--trash).
- **Share with a code** — tick some cards in the library and press **Share**: the skills you picked come preselected and listed first (with nothing picked it starts from the whole library). You get a 7-character code like `AB3K9MZ`
  and a link. On another computer, paste either one into **Import** and the same skills land in that library — validation and
  duplicate handling work exactly like a ZIP import. Bundles hold up to 2 MB and expire after 30 days.
- **JSON backup** — **Export › JSON** saves the picked skills (or all of them) to one local `.json` file with SHA-256 checksums; known token formats and your home folder path are redacted. **Import › JSON** verifies the file, scans every skill, and previews conflicts (**Skip / Overwrite / Keep both**) before anything changes.
- **New skill** — **New skill +** at the bottom of the sidebar starts a blank skill. <kbd>Ctrl+N</kbd> (<kbd>⌘N</kbd> on macOS) opens **Import → Link or code**.
- **Edit** — edit with a form (name · description · body) or the raw `SKILL.md`, plus bundled scripts and reference files.
  Rules (64-char lowercase-hyphen names, 1024-char descriptions, no XML tags …) are checked live as you type.
- **Claude app** — claude.ai and Claude desktop have no skills folder, so you upload a ZIP. One click builds it, and the app
  reminds you to re-upload when the library changes.
- **Clean up** — for skills with the same name but different content, pick one version to keep everywhere; skills in the
  legacy Codex location (`~/.codex/skills`) move to the current one (`~/.agents/skills`). Nothing is merged, replaced versions go to the trash.
- **Safe by default** — anything deleted or overwritten is moved to a trash folder, so mistakes can be undone.
- **Search anywhere** — <kbd>Shift+Alt+F</kbd> (<kbd>⌥⇧F</kbd> on macOS) opens the window with the search box focused. The app lives in the tray and tells you about new skills.
- **English and Korean** — follows your OS language, switchable under **General › Language**.

### Screens

**Library — search, tags, favorites and a verdict badge on every skill**

<p align="center"><img src="docs/screenshots/library.png" width="860" alt="Library" /></p>

**Overview — library and install locations at a glance, with the to-do list**

<p align="center"><img src="docs/screenshots/overview.png" width="860" alt="Overview" /></p>

**Install to every agent — one skill**

<p align="center"><img src="docs/screenshots/skill-install.png" width="860" alt="Install" /></p>

**Import from a link or code**

<p align="center"><img src="docs/screenshots/github-import.png" width="860" alt="Import" /></p>

**Share with a 7-character code**

<p align="center"><img src="docs/screenshots/share.png" width="860" alt="Share" /></p>

**Install locations**

<p align="center"><img src="docs/screenshots/targets.png" width="860" alt="Locations" /></p>

**Theme**

<p align="center"><img src="docs/screenshots/look.png" width="860" alt="Theme" /></p>

## Search, edit and files

<p align="center"><img src="docs/assets/library-search-edit.gif" width="860" alt="Search the library, open api-docs, rewrite its short description in the form while the live checks flip to No issues, save, then open a bundled script from the Files tab" /></p>

- **Search and filter** — the search box matches name, description and tags as you type; the filter tabs narrow to *Installed*, *Not installed*, *To do*, *Issues* or *Trash (n)*, and tag chips filter by tag. Sort by name or recently edited; favorites stay on top.
- **Edit in a form or the raw file** — change `name`, `description` and the Markdown body in the form, or switch to **Source** to edit the whole `SKILL.md` (frontmatter included).
- **Live checks** — the **Checks** card re-validates as you type: slug-shaped names (lowercase letters, digits and hyphens, up to 64 characters), descriptions that say what the skill does and when to use it (warned when under 20 or over 1024 characters), no XML tags in the description, and a non-empty body. Saving is one click, and with auto sync on the change flows to every untouched installed copy.
- **Files** — a skill is a folder. The **Files** tab lists `SKILL.md` plus anything bundled with it (scripts, reference docs, templates); text files open in an editor and can be added with **New file** or removed to the trash.

**Edit a skill — form, live checks and Save**

<p align="center"><img src="docs/screenshots/skill-edit.png" width="860" alt="Edit" /></p>

**Bundled files — SKILL.md, scripts and reference docs**

<p align="center"><img src="docs/screenshots/skill-files.png" width="860" alt="Files" /></p>

## Compare and update installed copies

<p align="center"><img src="docs/assets/compare-diff.gif" width="860" alt="Overview shows a copy that changed in place; Compare opens a line-by-line diff between the library original and the installed copy, overwrite replaces it, and Update brings another agent up to date" /></p>

- **One to-do list for every agent** — the **Overview** shows what needs attention: *installed copy is newer* (or *library is newer*), *update available* and skills that exist only in an agent (*not in library*), each with the action that fixes it.
- **Compare before you choose** — **Compare** opens a file-by-file, line-by-line diff between the library original (red `−`) and the installed copy (green `+`), including files that exist on only one side.
- **Pick the side** — from the same view, **Update library** pulls the edited copy into the library (installed → library), or **Revert installed copy** replaces the installed copy (library → installed). The button that keeps the newer side is highlighted, and the app asks again before replacing newer or longer content. Whichever you choose, the replaced content is backed up to the trash.
- **Update available** — when the library is newer than an installed copy, **Update** (or **Apply all updates** on the Overview) pushes the new version, and auto sync does the same by itself when it is on.

**Compare (diff) — library original vs installed copy**

<p align="center"><img src="docs/screenshots/diff.png" width="860" alt="Diff" /></p>

## Multi-select, drag box & Trash

<p align="center"><img src="docs/assets/library-multi-trash.gif" width="860" alt="Drag a purple selection box across four skill cards, confirm &quot;Move 4 skill(s) to the trash?&quot;, then open Trash (4) and press Restore on one skill" /></p>

- **Drag a box or tick cards** — drag from any blank spot on the library page (header, toolbar gaps, margins, gutters) to select every card the box touches; a plain click still opens a card. Hold Shift to add or Ctrl/⌘ to toggle; with either held, a drag that starts on a card draws the same box.
- **Favorites and categories** — hover a card and click ☆, or right-click it for favorite, category, select and move to trash. Create categories in the bar under the filter tabs, then sort skills into them by dragging cards onto a category, from the right-click menu, or in bulk from the selection bar. The category filter combines with the tabs, the search and tags. Deleting a category keeps its skills and makes them uncategorized. JSON backups do not include categories.
  You can also tick the checkbox on a card, or Shift-click for a range. While a selection is active, a plain click toggles a card instead of opening it.
- **Pick bar** — shows **n selected · Select all · Clear selection · Delete** at the bottom of the library.
- **Confirmed bulk delete** — **Delete** asks *“Move n skill(s) to the trash?”* with the skill names listed, and an optional checkbox to also remove unmodified installed copies from enabled apps.
  Nothing is erased: the skills move to the trash, and the toast points you there.
- **Trash tab** — the **Trash (n)** filter lists every deleted skill with its deletion time. **Restore** puts a skill back in the library with one click, **Delete permanently** (or **Empty trash**) removes the original and its trash record for good.
  Restore also refuses to overwrite a skill you created with the same name in the meantime.
- **Line effect** — selected cards get a violet outline with a soft ring (`#7C6BFF`), and checkboxes stay visible while picking so you can see exactly what will move.

**Select cards with a drag box or checkboxes**

<p align="center"><img src="docs/screenshots/select-bar.png" width="860" alt="Four selected skill cards with the selection bar" /></p>

**Trash (n) — Restore or delete permanently**

<p align="center"><img src="docs/screenshots/trash.png" width="860" alt="Trash tab listing deleted skills with Restore and Delete permanently" /></p>

## One-click sync & Skill Health

<p align="center"><img src="docs/assets/one-click-sync.gif" width="860" alt="Open one skill, press &quot;Install to all 7&quot;, watch Claude Code, Codex, Gemini CLI, Grok Build, Antigravity, Cursor and Windsurf turn &quot;Up to date&quot;, then check the Skill health report" /></p>

- **Install to all n** — a skill's **Install** tab counts the enabled locations that are missing it or out of date and installs it to all of them with one click.
  Every row flips from **Not installed** to **Up to date** and a toast names the agents that were installed to.
- **One source, many agents** — the same skill lands in Claude Code (`~/.claude/skills`), Codex (`~/.agents/skills`), Gemini CLI, Grok Build, Antigravity, Cursor and Windsurf, and later edits flow to every copy through auto sync.
- **Then check what it costs** — the **Skill health** page adds up the fixed context cost (est.) the installed skills take in every session, real invocations from Claude Code logs, unused skills and bloated descriptions — and archives what is not worth its tokens, with restore any time. Details in [Skill Health Report](#skill-health-report).

**Install to all 7 — one click**

<p align="center"><img src="docs/screenshots/skill-install-all.png" width="860" alt="Skill page after Install to all 7 with every location Up to date" /></p>

**Skill health report**

<p align="center"><img src="docs/screenshots/health.png" width="860" alt="Skill health report with context cost, invocations, unused skills and trim suggestions" /></p>

## Install locations

| Agent | User-wide | Project |
|---|---|---|
| Claude Code | `~/.claude/skills` | `<project>/.claude/skills` |
| Codex | `~/.agents/skills` | `<project>/.agents/skills` |
| Codex (legacy) | `$CODEX_HOME/skills` (default `~/.codex/skills`) — enabled on first launch if the folder exists | |
| Gemini CLI | `~/.gemini/skills` — enabled automatically if `~/.gemini` exists | `<project>/.gemini/skills` |
| Grok Build | `~/.grok/skills` — enabled automatically if `~/.grok` exists | `<project>/.grok/skills` |
| Antigravity | `~/.gemini/antigravity/skills` — enabled automatically if `~/.gemini/antigravity` exists | `<project>/.agent/skills` |
| Cursor | `~/.cursor/skills` — enabled automatically if `~/.cursor` exists | `<project>/.cursor/skills` |
| Windsurf | `~/.codeium/windsurf/skills` — enabled automatically if `~/.codeium/windsurf` exists | `<project>/.windsurf/skills` |
| Claude app | ZIP upload (Settings › Capabilities › Skills) | |

If your paths differ, use **Locations › Change path**. **Add project** lets you pick a project folder and adds the paths above for the agents you choose.

## Sync states

| State | Meaning | What you can do |
|---|---|---|
| Up to date | Same as the library | Remove |
| Update available | The library is newer | Update (automatic with auto sync) |
| Installed copy is newer · Library is newer · Contents differ | The installed copy differs from the library — it was edited in place, both sides were edited, or it is a same-named skill this app did not install. Which side is newer is judged by file modification times | Compare · Update library (installed → library) · Revert installed copy (library → installed) — the replaced side is backed up to the trash |

## Skill Health Report

*Is this skill worth it?* The **Skill health** page answers with two numbers per skill, both computed locally.

- **Fixed context cost (estimated)** — an agent preloads every installed skill's `name` and full `description` in every session.
  The app estimates that size in tokens with a simple, deliberately generous formula — no real tokenizer:
  `ceil(ASCII chars × 0.25 + other non-ASCII × 1 + CJK × 1.5 + emoji × 2) + 4` per skill. Every number from it is labeled **est.**
  You get the total for installed skills, for the whole library, and per install location.
- **Real invocations** — counted from Claude Code's local session logs (`~/.claude/projects/**/*.jsonl`): how often each skill was
  invoked in the last 30 and 90 days, and when it was last used. Logs are only read, never modified or sent anywhere.
  If there are no logs, or they cannot be read, the count is shown as **not measured** — which is not the same as 0.
  Only Claude Code logs are read for now; a skill installed only in other agents is also *not measured*.
  Claude Code deletes old logs, so the 90-day number only covers what is still on disk (the page shows how many days that is).
- **Unused skills** — installed in an enabled location, older than the window, and never invoked in it (30 days by default; 60 or 90 selectable). The badge tooltip and the skill page show why, with the actual value next to the threshold.
  The overview shows the summary: context per session (est.) · invocations in the last 30 days · unused skills · tokens saved by archiving them.
- **Archive in one click, restore any time** — archiving *moves* a skill to `_archive/<name>/` inside the library folder; nothing is deleted.
  Installed copies that this app installed and that were not edited since go to the trash; copies edited in place are left alone
  (and reported). **Restore** moves the skill back and reinstalls it where it was removed, without overwriting anything.
- **Bloated descriptions** — descriptions over the threshold (1024 characters by default) get a trim suggestion: a draft built from the
  first sentence plus the "when to use" sentences. It is a suggestion only — the app never edits the file for you.

The table on the page sorts by fixed cost, 30/90-day invocations, last use or status.
Formula, log-format details and limits are in [docs/SKILL-HEALTH.md](docs/SKILL-HEALTH.md).

## Development

Requirements: Rust (stable), Node 22, and on Linux the Tauri system libraries
(`libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev`).

```bash
npm install
```

```bash
npm run preview        # browser preview with mock data and live reload → http://127.0.0.1:5199
```

```bash
npm run dev            # the real app
```

```bash
npm test               # cargo test --workspace
```

```bash
npm run lint           # clippy + UI checks (JS syntax, no inline <style>, every t('…') translated)
```

```bash
npm run screenshots    # docs/screenshots/*.png (English) and docs/screenshots/ko/*.png (Korean)
```

```bash
npm run demo           # docs/screenshots/demo.gif · demo-ko.gif (25 fps, needs ffmpeg; with gifsicle the GIF is ~3× smaller)
```

```bash
npm run build          # local installer for this OS
```

```bash
npm run build:mac      # on a Mac: universal .app + .dmg (rustup target add aarch64-apple-darwin x86_64-apple-darwin)
```

UI work happens in the browser preview without Tauri: `scripts/mock-api.js` provides a fake bridge with the same shape as the app.
Append `?lang=en|ko`, `?mode=light`, `?preset=forest`, `?empty=1`, `?welcome=1`, `?update=1` or `?importsec=caution|block` to the preview URL to see other states.

### Translations

UI strings are written as `t('Korean source')` and translated in [`ui/shared/i18n-en.js`](ui/shared/i18n-en.js);
messages from Rust use `tr!("한국어", "English")`. `npm run lint` fails if a string has no English translation.

## Project layout

```
crates/core/        pure logic + unit tests (SKILL.md parsing and checks, library, install/sync, settings, ZIP,
                    GitHub URL import, diff, skill health report, security scan (mcp-firewall port), i18n)
crates/devserver/   browser preview server
src-tauri/src/      app shell: commands, tray, windows, hotkeys, workers, updater, GitHub download, security gates
ui/shared/          tokens.css, theme.js, i18n.js + i18n-en.js, util.js, icons.js, logos.js, bridge.js
ui/dashboard/       dashboard (Overview · Library · Skill · Locations · Skill health · Theme · Alerts & Shortcuts · General)
scripts/            mock-api.js, preview.js, demo-gif.js, check-ui.js, make-icons.py, make-logos.js
docs/assets/        README demo GIFs (overview, security gatekeeper, search & edit, compare, multi-select & trash, one-click sync)
docs/screenshots/   README static screenshots (English at the root, Korean under ko/)
```

Settings live in the app data folder — `%APPDATA%\com.cheapbutsimilar.skillslibrary\settings.json` on Windows,
`~/Library/Application Support/com.cheapbutsimilar.skillslibrary/settings.json` on macOS —
and install records in `installs.json` next to it, both written atomically. The library defaults to `library` in the same folder
and can be moved to a Git or cloud-drive folder under **General › Library folder**.

See [docs/RELEASE.md](docs/RELEASE.md) for releases and auto-update.

## License

MIT

Agent logos come from [LobeHub Icons](https://github.com/lobehub/lobe-icons) (MIT) via `scripts/make-logos.js`.
The trademarks belong to Anthropic, OpenAI, Google, xAI, Anysphere and Cognition; they are used only to show which agent is which.

## Sister project

**[Agent-Meter](https://github.com/cheapbutsimilar/Agent-Meter)** — a desktop widget that tracks how much of your AI coding agents' usage you have used and have left.

## Credits

**Built with** — `Pickle` · `OpenAI Codex`

**Security engines & inspiration**

- [`mcp-firewall`](https://github.com/cheapbutsimilar/mcp-firewall) — the original source of 62 of the 65 built-in Rust security rules (ported as the native scan engine).
- [NVIDIA SkillSpector](https://github.com/NVIDIA/SkillSpector) (Apache 2.0) — the optional Deep Scan CLI integration and reference for additional security rules.
