# Skills Library

**English** | [한국어](README.ko.md) | [日本語](README.ja.md) | [简体中文](README.zh-CN.md)

A desktop app that keeps all your **agent skills in one place** — for Claude, Claude Code, Codex, Gemini CLI, Grok Build, Antigravity, Cursor and Windsurf.
Keep the originals in a library, install them wherever you need them, and every edit flows to the installed copies.

![Demo: import a skill from a GitHub URL, install it to every agent at once, compare an edited copy and share the library with a 7-character code](docs/screenshots/demo.gif)

## Download

**[⬇ Download the latest release](https://github.com/cheapbutsimilar/Skills-Library/releases/latest)** — supported on **Windows 10/11 (x64)** and **macOS 11 Big Sur or later (Apple Silicon and Intel)**.

| Platform | File | Install |
|---|---|---|
| Windows | `…_x64-setup.exe` | Run the installer |
| macOS | `…_universal.dmg` | Open it and drag **Skills Library** into **Applications** |

The app checks for updates automatically and asks before installing. Open **Patch Notes** in Settings to read earlier releases. Installers are built by the public
[release workflow](.github/workflows/release.yml) and every auto-update is verified with the app's update signature.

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

- **Library** — collect skills (folders containing a `SKILL.md`) and organize them with search, tags and favorites.
- **Install everywhere** — install, update or remove a skill for Claude Code, Codex, Gemini CLI, Grok Build, Antigravity,
  Cursor, Windsurf and any project folder — one location at a time, or **all enabled agents in one click**.
  It goes the other way too: pick **one location and install the whole library** with **Install everything to an agent**
  (or the **Install n** button on an agent's card). It fills in what is missing or out of date and leaves copies you edited in place alone.
- **Sync** — content hashes are recorded at install time, so the app knows whether the library or the installed copy changed.
  With auto sync on (the default), edits in the library spread to every installed copy right away. Copies edited in place are left alone.
- **Diff before you choose** — when an installed copy was *changed in place* or *both sides changed*, open **Compare** to see a
  file-by-file, line-by-line diff between the library original and the installed copy, then import or overwrite from the same view.
- **Import from GitHub** — paste a repository or folder URL (`https://github.com/owner/repo` or `…/tree/branch/path`).
  Every folder with a `SKILL.md` is downloaded, validated and added to the library. Folders, ZIP and `.skill` files work too, and so does a single `.md` file (missing frontmatter is filled in from the file name and first paragraph) —
  even by drag and drop. On first launch, skills that are already installed are copied into the library (originals untouched).
- **Security scan before import and install** — every skill is statically scanned by a built-in Rust port of [mcp-firewall](https://github.com/cheapbutsimilar/mcp-firewall)
  (6 engines · 65 rules, no Node.js needed) and rated **SAFE / CAUTION / BLOCK** with a 0–100 risk score. See [Security scan](#security-scan).
- **Share with a code** — pick some skills or the whole library and press **Share**: you get a 7-character code like `AB3K9MZ`
  and a link. On another computer, paste either one into **Import** and the same skills land in that library — validation and
  duplicate handling work exactly like a ZIP import. Bundles hold up to 2 MB and expire after 30 days.
- **Edit** — edit with a form (name · description · body) or the raw `SKILL.md`, plus bundled scripts and reference files.
  Rules (64-char lowercase-hyphen names, 1024-char descriptions, no XML tags …) are checked live as you type.
- **Claude app** — claude.ai and Claude desktop have no skills folder, so you upload a ZIP. One click builds it, and the app
  reminds you to re-upload when the library changes.
- **Clean up** — for skills with the same name but different content, pick one version to keep everywhere; skills in the
  legacy Codex location (`~/.codex/skills`) move to the current one (`~/.agents/skills`). Nothing is merged, replaced versions go to the trash.
- **Safe by default** — anything deleted or overwritten is moved to a trash folder, so mistakes can be undone.
- **Search anywhere** — <kbd>Ctrl+Alt+K</kbd> (<kbd>⌥⌘K</kbd> on macOS) opens the window with the search box focused. The app lives in the tray and tells you about new skills.
- **English and Korean** — follows your OS language, switchable under **General › Language**.

| Library | Compare (diff) |
|---|---|
| ![Library](docs/screenshots/library.png) | ![Diff](docs/screenshots/diff.png) |
| **Install to every agent** | **Import from a link or code** |
| ![Install](docs/screenshots/skill-install.png) | ![Import](docs/screenshots/github-import.png) |
| **Share with a 7-character code** | **Edit a skill** |
| ![Share](docs/screenshots/share.png) | ![Edit](docs/screenshots/skill-edit.png) |
| **Locations** | **Overview** |
| ![Locations](docs/screenshots/targets.png) | ![Overview](docs/screenshots/overview.png) |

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
| Changed in place | Someone edited the installed copy | Compare · Import (installed → library) · Overwrite |
| Both changed | Both sides were edited | Compare · Import · Overwrite (the other side is backed up to the trash) |
| Different skill, same name | Not installed by this app, only the name matches | Compare · Import · Overwrite |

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
- **Dead skills** — installed in an enabled location, older than the window, and never invoked in it (30 days by default; 60 or 90 selectable).
  The overview shows the summary: context per session (est.) · invocations in the last 30 days · dead skills · tokens saved by archiving them.
- **Archive in one click, restore any time** — archiving *moves* a skill to `_archive/<name>/` inside the library folder; nothing is deleted.
  Installed copies that this app installed and that were not edited since go to the trash; copies edited in place are left alone
  (and reported). **Restore** moves the skill back and reinstalls it where it was removed, without overwriting anything.
- **Bloated descriptions** — descriptions over the threshold (1024 characters by default) get a trim suggestion: a draft built from the
  first sentence plus the "when to use" sentences. It is a suggestion only — the app never edits the file for you.

The table on the page sorts by fixed cost, 30/90-day invocations, last use or status.
Formula, log-format details and limits are in [docs/SKILL-HEALTH.md](docs/SKILL-HEALTH.md).

## Security scan

Skills are instructions and scripts an agent will follow, so the app checks them before they get near one.
The scanner is a Rust port of [mcp-firewall](https://github.com/cheapbutsimilar/mcp-firewall) v0.1.0 compiled into the app: nothing extra to install, nothing in the skill is executed,
and no file content leaves your computer (a GitHub import only asks the GitHub API for the repository's public metadata).

- **Optional Deep Scan (SkillSpector)** runs the external CLI only when requested. Install it with
  `uv tool install --python 3.13 skillspector` and configure its AI provider. Depending on that configuration,
  the CLI may send skill content to an external service. Its report is separate from the built-in verdict.
- **Six engines, 65 rules** (62 upstream plus tool poisoning, dependency source redirection and excessive permissions) — prompt injection and hidden instructions, obfuscation, install hooks and supply chain, exfiltration,
  shell execution and sandbox escape, and trust signals (repository age, stars, license … — for GitHub imports).
- **Verdict** — a 0–100 risk score: **SAFE** (0–9), **CAUTION** (10–49), **BLOCK** (50–100). Any critical finding is a BLOCK.
  A scan that could not read everything (a file over 2 MB, more than 5,000 files / 80 MB, an unreadable file) is never SAFE.
- **Import gate** — GitHub URLs, folders, ZIP / `.skill` files, single `.md` files, drag and drop and share codes are scanned
  before anything is saved. SAFE goes straight in. CAUTION shows the findings and waits for you to confirm.
  BLOCK is held back by default and shows the evidence (file · line · rule ID · why); importing anyway takes an explicit checkbox.
- **Install gate** — installing a skill whose last scan is BLOCK (to an agent, or as a ZIP for the Claude app) shows the same
  warning and checkbox first. Bulk install, *apply all updates* and auto sync skip BLOCK skills and tell you which ones.
- **Badges and evidence** — every skill card and skill page shows the verdict and score. Click it to see each finding
  (rule, file and line, the matched text, why it matters, how to fix it) and press **Rescan** after editing.
  Skills are rescanned in the background whenever their content changes.

Skills that were already on your machine (the first-launch import, importing from an install location, pulling an edited copy)
are not held back; they are scanned right afterwards and get a badge. A static scan lowers risk but is not a guarantee — still read what you install.

`cargo test --workspace` runs the upstream rule cases and fixtures, ported with the engine
(`crates/core/tests/fixtures/mcp-firewall` — inert samples that are only ever read).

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
