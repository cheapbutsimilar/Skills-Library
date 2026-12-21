# Skills Library

[English](README.md) | **한국어** | [日本語](README.ja.md) | [简体中文](README.zh-CN.md)

Claude · Claude Code · Codex · Gemini CLI · Grok Build · Antigravity · Cursor · Windsurf **스킬을 한곳에서 관리하는 데스크톱 앱**이에요.
스킬 원본은 라이브러리에 두고, 필요한 곳에 설치하고, 고치면 설치된 곳에도 바로 반영해요.

![데모: GitHub 주소로 스킬을 가져와 모든 에이전트에 한 번에 설치하고, 바뀐 설치본을 비교해 덮어쓴 뒤 7자리 코드로 공유해요](docs/screenshots/demo-ko.gif)

## 내려받기

**[⬇ 최신 버전 내려받기](https://github.com/cheapbutsimilar/Skills-Library/releases/latest)** — **Windows 10/11 (x64)**, **macOS 11 Big Sur 이상 (Apple Silicon·Intel)**을 지원해요.

| 플랫폼 | 파일 | 설치 |
|---|---|---|
| Windows | `…_x64-setup.exe` | 설치 파일을 실행해요 |
| macOS | `…_universal.dmg` | 열어서 **Skills Library**를 **응용 프로그램** 폴더로 끌어다 놓아요 |

앱이 새 버전을 자동으로 확인하고 설치 전에 물어봐요. 설정의 **패치노트 보기**에서 이전 버전의 변경 사항을 읽을 수 있어요. 설치 파일은 이 저장소의 공개
[릴리스 워크플로](.github/workflows/release.yml)가 만들고, 자동 업데이트는 모두 앱의 업데이트 서명으로 검증해요.

> **Windows SmartScreen 경고** — 설치 파일에 아직 유료 코드 서명 인증서가 없어서, 처음 실행할 때
> *“Windows의 PC 보호”* 창이 뜰 수 있어요. **추가 정보 → 실행**을 누르면 돼요.

> **macOS Gatekeeper (“확인되지 않은 개발자”)** — 아직 Apple 공증(notarization)을 받지 않아서 처음 실행이 막힐 수 있어요.
> **응용 프로그램** 폴더에서 **Skills Library를 우클릭(또는 Control+클릭) → 열기**를 누르고, 뜨는 창에서 한 번 더 **열기**를 누르세요. 처음 한 번만 하면 돼요.
> *“손상되었기 때문에 열 수 없습니다”*라고 나오면 터미널에서 내려받기 격리 표시를 지운 뒤 다시 여세요.
>
> ```bash
> xattr -cr "/Applications/Skills Library.app"
> ```

## 무엇을 하나요

- **라이브러리** — 스킬(`SKILL.md`가 든 폴더)을 모아 두고 검색·태그·즐겨찾기로 정리해요.
- **어디든 설치** — Claude Code, Codex, Gemini CLI, Grok Build, Antigravity, Cursor, Windsurf, 프로젝트 폴더에 설치·업데이트·제거해요.
  한 곳씩 해도 되고, **켜진 에이전트 전부에 한 번에** 설치할 수도 있어요.
  반대로 **에이전트(설치 위치) 하나를 골라 라이브러리 스킬을 전부** 넣을 수도 있어요 — 설치 위치 화면의 **에이전트에 전체 설치**나
  에이전트 카드의 **n개 설치** 버튼을 누르면 설치 안 된 것과 업데이트가 있는 것만 채우고, 그 자리에서 따로 고친 설치본은 그대로 둬요.
- **동기화** — 설치할 때 내용 해시를 기록해 두고, 라이브러리와 설치본 중 어느 쪽이 바뀌었는지 알려줘요.
  자동 동기화를 켜 두면(기본) 라이브러리에서 고친 내용이 설치된 곳에 바로 퍼져요. 설치 위치에서 따로 고친 건 건드리지 않아요.
- **고르기 전에 차이 비교** — 설치본이 *바뀜* 또는 *양쪽 다 바뀜* 상태면 **비교**를 눌러 라이브러리 원본과 설치본의 차이를
  파일·줄 단위로 보고, 같은 화면에서 가져오기나 덮어쓰기를 골라요.
- **GitHub에서 가져오기** — 저장소나 하위 폴더 주소(`https://github.com/owner/repo`, `…/tree/branch/path`)를 붙여 넣으면
  `SKILL.md`가 있는 폴더를 내려받아 검사한 뒤 라이브러리에 바로 넣어요. 폴더·ZIP·`.skill` 파일은 물론 `.md` 파일 하나만으로도 가져올 수 있고(머리말이 없으면 파일 이름·첫 문단으로 채워요), 창에 끌어다 놓아도 돼요.
  처음 켜면 이미 설치된 스킬을 라이브러리로 복사해 와요(원본은 그대로).
- **가져오기·설치 전 보안 검사** — 모든 스킬을 앱에 내장된 [mcp-firewall](https://github.com/cheapbutsimilar/mcp-firewall)의 Rust 포팅(엔진 6개 · 룰 65개, Node.js 불필요)으로
  정적 검사해서 **SAFE / CAUTION / BLOCK**과 0~100 위험 점수로 판정해요. [보안 검사](#보안-검사)를 보세요.
- **공유 코드로 주고받기** — 스킬 일부나 라이브러리 전체를 골라 **공유**를 누르면 `AB3K9MZ` 같은 7자리 코드와 링크가 나와요.
  다른 컴퓨터에서는 **가져오기**에 코드나 링크를 붙여 넣기만 하면 같은 스킬이 그 라이브러리에 들어와요.
  검사·중복 처리는 ZIP 가져오기와 똑같고, 묶음은 2MB까지·30일 뒤 자동 만료예요.
- **편집** — 양식(name·description·본문) 또는 SKILL.md 원본으로 고치고, 스크립트·참고 문서 같은 다른 파일도 편집해요.
  저장하기 전에 규칙(이름 64자·소문자·하이픈, 설명 1024자, XML 태그 금지 …)을 실시간으로 검사해요.
- **Claude 앱** — claude.ai·Claude 데스크톱은 스킬 폴더가 없어서 ZIP으로 올려요. 버튼 한 번으로 ZIP을 만들고,
  내보낸 뒤 라이브러리가 바뀌면 다시 올리라고 알려줘요.
- **정리** — 이름이 같은데 내용이 다른 스킬은 남길 버전을 하나 골라 라이브러리와 설치된 곳 전부를 맞추고,
  예전 Codex 위치(`~/.codex/skills`)의 스킬은 현 위치(`~/.agents/skills`)로 옮겨요. 내용을 섞지 않고, 밀려난 버전은 휴지통에 백업해요.
- **안전** — 지우거나 덮어쓰는 건 모두 휴지통 폴더로 옮겨요. 실수해도 되살릴 수 있어요.
- **어디서든 검색** — <kbd>Ctrl+Alt+K</kbd>(macOS는 <kbd>⌥⌘K</kbd>)로 창을 열고 바로 검색해요. 트레이에 머물면서 새 스킬이 생기면 알려줘요.
- **한국어·영어** — 운영체제 언어를 따라가고, **일반 › 언어**에서 바꿀 수 있어요.

| 라이브러리 | 차이 비교 |
|---|---|
| ![라이브러리](docs/screenshots/ko/library.png) | ![차이 비교](docs/screenshots/ko/diff.png) |
| **모든 에이전트에 설치** | **링크·코드로 가져오기** |
| ![설치](docs/screenshots/ko/skill-install.png) | ![가져오기](docs/screenshots/ko/github-import.png) |
| **7자리 코드로 공유** | **스킬 편집** |
| ![공유](docs/screenshots/ko/share.png) | ![편집](docs/screenshots/ko/skill-edit.png) |
| **테마** | **설치 위치** |
| ![테마](docs/screenshots/ko/look.png) | ![설치 위치](docs/screenshots/ko/targets.png) |

## 설치 위치

| 에이전트 | 사용자 전체 | 프로젝트 |
|---|---|---|
| Claude Code | `~/.claude/skills` | `<프로젝트>/.claude/skills` |
| Codex | `~/.agents/skills` | `<프로젝트>/.agents/skills` |
| Codex (예전 위치) | `$CODEX_HOME/skills` (기본 `~/.codex/skills`) — 폴더가 있으면 처음 켤 때 자동으로 켜져요 | |
| Gemini CLI | `~/.gemini/skills` — `~/.gemini`가 있으면 자동으로 켜져요 | `<프로젝트>/.gemini/skills` |
| Grok Build | `~/.grok/skills` — `~/.grok`가 있으면 자동으로 켜져요 | `<프로젝트>/.grok/skills` |
| Antigravity | `~/.gemini/antigravity/skills` — `~/.gemini/antigravity`가 있으면 자동으로 켜져요 | `<프로젝트>/.agent/skills` |
| Cursor | `~/.cursor/skills` — `~/.cursor`가 있으면 자동으로 켜져요 | `<프로젝트>/.cursor/skills` |
| Windsurf | `~/.codeium/windsurf/skills` — `~/.codeium/windsurf`가 있으면 자동으로 켜져요 | `<프로젝트>/.windsurf/skills` |
| Claude 앱 | ZIP 업로드 (설정 › 기능 › 스킬) | |

경로가 다르면 **설치 위치 › 경로 바꾸기**로 맞추면 돼요. **프로젝트 추가**로 폴더를 고르면 고른 에이전트의 위 경로가 자동으로 붙어요.

## 동기화 상태

| 상태 | 뜻 | 할 수 있는 것 |
|---|---|---|
| 최신 | 라이브러리와 같아요 | 제거 |
| 업데이트 있음 | 라이브러리가 더 새로워요 | 업데이트 (자동 동기화가 켜져 있으면 저절로) |
| 설치본이 바뀜 | 설치 위치에서 누가 고쳤어요 | 비교 · 가져오기(설치본 → 라이브러리) · 덮어쓰기 |
| 양쪽 다 바뀜 | 둘 다 고쳐졌어요 | 비교 · 가져오기 · 덮어쓰기 (어느 쪽이든 다른 쪽은 휴지통에 백업) |
| 이름 같은 다른 스킬 | 이 앱이 설치하지 않은, 이름만 같은 스킬이에요 | 비교 · 가져오기 · 덮어쓰기 |

## 스킬 건강 리포트 (Skill Health Report)

*이 스킬, 값어치 있나?* **스킬 건강** 화면이 스킬마다 두 숫자로 답해요. 둘 다 이 컴퓨터 안에서만 계산해요.

- **컨텍스트 고정비 (추정)** — 에이전트는 설치된 모든 스킬의 `name`과 `description` 전체를 매 세션 미리 실어요.
  그 크기를 토큰으로 어림해요. 실제 토크나이저가 아니라 넉넉하게 잡은 단순한 식이에요:
  스킬마다 `올림(ASCII 글자 × 0.25 + 그 밖의 비ASCII × 1 + CJK × 1.5 + 이모지 × 2) + 4`. 이 식에서 나온 숫자에는 모두 **추정**이라고 적어요.
  설치된 스킬 합계, 라이브러리 전체, 설치 위치별 값을 보여줘요.
- **실제 발동 횟수** — Claude Code의 로컬 세션 로그(`~/.claude/projects/**/*.jsonl`)에서 스킬별 최근 30일·90일 발동 횟수와
  마지막 발동 시각을 읽어요. 로그는 읽기만 하고, 고치거나 어디로 보내지 않아요.
  로그가 없거나 읽을 수 없으면 **측정 안 됨**으로 보여줘요 — 0회와 달라요.
  지금은 Claude Code 로그만 읽어서, 다른 에이전트에만 설치된 스킬도 *측정 안 됨*이에요.
  Claude Code는 오래된 로그를 지우기 때문에 90일 숫자는 남아 있는 기간만 반영해요 (며칠치가 남았는지 화면에 나와요).
- **죽은 스킬** — 켜진 설치 위치에 설치돼 있고, 기준 기간보다 오래됐는데, 그 기간 동안 한 번도 안 불린 스킬이에요 (기본 30일, 60·90일 선택 가능).
  개요 맨 위에 요약이 나와요: 컨텍스트 X.Xk tok(추정)/세션 · 최근 30일 발동 N회 · 죽은 스킬 M개 · 정리 시 Y.Yk tok 절약.
- **원클릭 보관, 언제든 복원** — 보관은 스킬을 라이브러리 폴더의 `_archive/<이름>/`으로 **옮기는** 거예요. 지우지 않아요.
  이 앱이 설치했고 그 뒤로 바뀌지 않은 설치본은 휴지통으로 옮기고, 설치 위치에서 따로 고친 설치본은 그대로 둬요 (어디에 남았는지 알려줘요).
  **복원**하면 라이브러리로 되돌리고, 치웠던 곳에 다시 설치해요. 다른 것을 덮어쓰지 않아요.
- **비대한 description** — 기준(기본 1024자)을 넘는 description에는 압축 제안을 보여줘요: 첫 문장과 "언제 쓰는지" 문장만 추려 낸 초안이에요.
  제안일 뿐이에요 — 파일을 대신 고치지 않아요.

화면의 표는 고정비·30일·90일 발동·마지막 발동·상태로 정렬할 수 있어요.
추정식, 로그 형식, 제한은 [docs/SKILL-HEALTH.md](docs/SKILL-HEALTH.md)에 있어요.

## 보안 검사

스킬은 에이전트가 그대로 따르는 지시와 스크립트라서, 에이전트에 닿기 전에 앱이 먼저 검사해요.
검사 엔진은 [mcp-firewall](https://github.com/cheapbutsimilar/mcp-firewall) v0.1.0을 Rust로 옮겨 앱에 넣은 거예요. 따로 설치할 것이 없고, 스킬 안의 어떤 것도 실행하지 않으며,
파일 내용은 컴퓨터 밖으로 나가지 않아요 (GitHub에서 가져올 때만 GitHub API에 저장소 공개 정보를 물어봐요).

- **심층 검사 (SkillSpector)** 는 선택 기능이에요. `uv tool install --python 3.13 skillspector`로 설치하고 AI 제공자를 설정하세요.
  심층 검사를 누르면 외부 CLI가 설정에 따라 스킬 내용을 외부 서비스로 보낼 수 있어요. 결과는 내장 판정과 별도로 표시해요.
- **엔진 6개, 룰 65개** (기존 62개와 도구 설명 오염·의존성 소스 리디렉션·과도한 권한 요구) — 프롬프트 인젝션·숨긴 지시, 난독화, 설치 훅·공급망, 정보 유출, 셸 실행·격리 우회,
  신뢰 신호(저장소 나이·스타·라이선스 … — GitHub에서 가져올 때).
- **판정** — 위험 점수 0~100: **SAFE**(0~9), **CAUTION**(10~49), **BLOCK**(50~100). 치명 등급이 하나라도 나오면 BLOCK이에요.
  다 읽지 못한 검사(2MB를 넘는 파일, 파일 5,000개 · 80MB 초과, 읽지 못한 파일)는 SAFE가 되지 않아요.
- **가져오기 게이트** — GitHub 주소, 폴더, ZIP / `.skill`, `.md` 파일 하나, 끌어다 놓기, 공유 코드 모두 저장하기 직전에 검사해요.
  SAFE는 바로 들어와요. CAUTION은 탐지 내용을 보여주고 확인을 받아요.
  BLOCK은 기본으로 막고 근거(파일 · 줄 · 룰 ID · 설명)를 보여줘요. 그래도 가져오려면 체크박스로 한 번 더 확인해야 해요.
- **설치 게이트** — 마지막 검사가 BLOCK인 스킬을 에이전트에 설치하거나 Claude 앱용 ZIP으로 내보내려 하면 같은 경고와 체크박스가 먼저 떠요.
  전체 설치, 업데이트 모두 적용, 자동 동기화는 BLOCK 스킬을 건너뛰고 어떤 스킬인지 알려줘요.
- **배지와 근거** — 스킬 카드와 스킬 화면에 판정과 점수가 보여요. 누르면 탐지 건마다 룰, 파일과 줄, 걸린 글자, 왜 위험한지,
  어떻게 고치는지를 보여주고, 고친 뒤에는 **재스캔**을 눌러 다시 검사해요. 내용이 바뀐 스킬은 백그라운드에서 다시 검사해요.

이미 컴퓨터에 있던 스킬(첫 실행 때 가져오기, 설치 위치에서 가져오기, 고친 설치본 가져오기)은 막지 않아요. 가져온 직후에 검사해서 배지를 달아요.
정적 검사는 위험을 줄여 주지만 보증은 아니에요 — 설치하는 스킬은 직접 한 번 읽어 보세요.

`cargo test --workspace`는 엔진과 함께 옮겨 온 원본의 룰 케이스와 픽스처(`crates/core/tests/fixtures/mcp-firewall` — 읽기만 하는 무해한 본보기)를 돌려요.

## 개발

필요한 것: Rust(stable), Node 22, 그리고 리눅스라면 Tauri 시스템 라이브러리
(`libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev`).

```bash
npm install
```

```bash
npm run preview        # 브라우저 미리보기 (가짜 데이터, 자동 새로고침) → http://127.0.0.1:5199
```

```bash
npm run dev            # 실제 앱
```

```bash
npm test               # cargo test --workspace
```

```bash
npm run lint           # clippy + UI 검사 (JS 문법, 인라인 <style> 금지, 모든 t('…')에 영어 번역)
```

```bash
npm run screenshots    # docs/screenshots/*.png (영어), docs/screenshots/ko/*.png (한국어)
```

```bash
npm run demo           # docs/screenshots/demo.gif · demo-ko.gif (25fps, ffmpeg 필요 · gifsicle이 있으면 더 작아져요)
```

```bash
npm run build          # 로컬 설치 파일
```

```bash
npm run build:win      # 리눅스에서 Windows 설치 파일 만들기 (mingw-w64, nsis 필요)
```

```bash
npm run build:mac      # Mac에서 유니버설 .app + .dmg 만들기 (rustup target add aarch64-apple-darwin x86_64-apple-darwin)
```

UI 작업은 Tauri 없이 브라우저 미리보기에서 해요. `scripts/mock-api.js`가 앱과 같은 모양의 가짜 브리지를 줘요.
미리보기 주소 뒤에 `?lang=ko`, `?mode=light`, `?preset=forest`, `?empty=1`, `?welcome=1`, `?update=1`, `?importsec=caution|block`을 붙여 여러 상태를 볼 수 있어요.

### 번역

화면 글자는 `t('한국어 원문')`으로 쓰고 영어는 [`ui/shared/i18n-en.js`](ui/shared/i18n-en.js)에 넣어요.
Rust에서 보내는 메시지는 `tr!("한국어", "English")`로 써요. 영어 번역이 빠지면 `npm run lint`가 실패해요.

## 구조

```
crates/core/        순수 로직 + 단위 테스트 (SKILL.md 파싱·검사, 라이브러리, 설치·동기화, 설정, ZIP,
                    GitHub 가져오기, 차이 비교, 스킬 건강 리포트, 보안 검사(mcp-firewall 포팅), 다국어 메시지)
crates/devserver/   브라우저 미리보기 서버
src-tauri/src/      앱 뼈대: 명령, 트레이, 창, 단축키, 워커, 자동 업데이트, GitHub 내려받기, 보안 게이트
ui/shared/          tokens.css, theme.js, i18n.js + i18n-en.js, util.js, icons.js, logos.js, bridge.js
ui/dashboard/       대시보드 (개요 · 라이브러리 · 스킬 · 설치 위치 · 스킬 건강 · 테마 · 알림·단축키 · 일반)
scripts/            mock-api.js, preview.js, demo-gif.js, check-ui.js, make-icons.py, make-logos.js
```

설정은 앱 데이터 폴더(Windows `%APPDATA%\com.cheapbutsimilar.skillslibrary\settings.json`,
macOS `~/Library/Application Support/com.cheapbutsimilar.skillslibrary/settings.json`)에,
설치 기록은 같은 폴더의 `installs.json`에 원자적으로 저장해요. 라이브러리 기본 위치도 그 아래 `library`이고,
**일반 › 라이브러리 폴더**에서 Git·클라우드 드라이브 폴더로 바꿀 수 있어요.

디자인 시스템과 데스크톱 앱 뼈대는 [docs/HANDOFF.md](docs/HANDOFF.md)를 따랐어요. 배포는 [docs/RELEASE.md](docs/RELEASE.md)를 보세요.

## 라이선스

MIT

에이전트 로고는 [LobeHub Icons](https://github.com/lobehub/lobe-icons)(MIT)의 SVG를 `scripts/make-logos.js`로 가져왔어요.
로고의 상표권은 Anthropic, OpenAI, Google, xAI, Anysphere, Cognition에 있고, 어느 에이전트인지 표시하는 용도로만 써요.

## 자매 프로젝트

**[Agent-Meter](https://github.com/cheapbutsimilar/Agent-Meter)** — AI 코딩 에이전트를 얼마나 썼고 얼마나 남았는지 보여주는 데스크톱 위젯이에요.
