<div align="center">

# Skills Library

**모든 에이전트 스킬을 한곳에 — 앱에 내장된 보안 게이트키퍼와 함께.**

[![Built-in Security Gatekeeper — mcp-firewall · native Rust engine](https://img.shields.io/badge/Built--in%20Security%20Gatekeeper-mcp--firewall%20%C2%B7%20native%20Rust%20engine-7C6BFF?style=for-the-badge&labelColor=18181B)](#보안-게이트키퍼)

[![엔진 6개 — 룰 65개](https://img.shields.io/badge/%EC%97%94%EC%A7%84%206%EA%B0%9C-%EB%A3%B0%2065%EA%B0%9C-10B981?style=for-the-badge&labelColor=18181B)](#보안-게이트키퍼)
[![제로 실행 — 오프라인 · Node.js 불필요](https://img.shields.io/badge/%EC%A0%9C%EB%A1%9C%20%EC%8B%A4%ED%96%89-%EC%98%A4%ED%94%84%EB%9D%BC%EC%9D%B8%20%C2%B7%20Node.js%20%EB%B6%88%ED%95%84%EC%9A%94-7C6BFF?style=for-the-badge&labelColor=18181B)](#보안-게이트키퍼)
[![판정 — SAFE 0–9 · CAUTION 10–49 · BLOCK 50–100](https://img.shields.io/badge/%ED%8C%90%EC%A0%95-SAFE%200%E2%80%939%20%C2%B7%20CAUTION%2010%E2%80%9349%20%C2%B7%20BLOCK%2050%E2%80%93100-FF453A?style=for-the-badge&labelColor=18181B)](#보안-게이트키퍼)

Claude · Claude Code · Codex · Gemini CLI · Grok Build · Antigravity · Cursor · Windsurf **스킬을 한곳에서 관리하는 데스크톱 앱**이에요.
스킬 원본은 라이브러리에 두고, 필요한 곳에 설치하고, 고치면 설치된 곳에도 바로 반영해요.

[English](README.md) | **한국어** | [日本語](README.ja.md) | [简体中文](README.zh-CN.md)

</div>


## 한눈에 보기

<p align="center"><img src="docs/assets/hero-overview.gif" width="860" alt="전체 데모: 라이브러리에서 검색하고 스킬을 골라 연 뒤, 프롬프트 인젝션을 숨긴 GitHub 가져오기가 BLOCK 100으로 막히고, 7곳에 모두 설치를 누르면 모든 에이전트가 최신이 돼요" /></p>

핵심 흐름을 차분하게 한 번에 둘러보는 데모예요 — 모든 화면은 실제 대시보드예요.

1. **라이브러리** — 검색하고, 끌어서 고르고, 스킬을 열어요 → [검색·편집·파일](#검색편집파일)
2. **보안 게이트** — 프롬프트 인젝션과 자격 증명 유출을 숨긴 GitHub 가져오기가 근거 리포트와 함께 **BLOCK 100**으로 막혀요 → [보안 게이트키퍼](#보안-게이트키퍼)
3. **원클릭 동기화** — **7곳에 모두 설치**를 누르면 Claude Code, Codex, Gemini CLI, Grok Build, Antigravity, Cursor, Windsurf에 한 번에 들어가요 → [원클릭 동기화 & 스킬 건강](#원클릭-동기화--스킬-건강)

## 보안 게이트키퍼

**내장 보안 게이트키퍼(Built-in Security Gatekeeper) — [`mcp-firewall`](https://github.com/cheapbutsimilar/mcp-firewall) 네이티브 Rust 엔진.**

검사 엔진은 `mcp-firewall` v0.1.0을 Rust로 옮겨 앱 안(`crates/core/src/security`)에 그대로 넣었어요. Node.js도, 따로 설치할 것도 없어요.
스킬 안의 어떤 것도 실행하지 않는 **제로 실행(zero-execution)·오프라인** 사전 검사로, **엔진 6개 · 룰 65개**(mcp-firewall에서 옮긴 62개 + Skills-Library 자체 룰 3개)가 스킬이 에이전트에 닿기 전에 먼저 봐요.

<p align="center"><img src="docs/assets/hero-security-gate.gif" width="860" alt="내장 보안 게이트키퍼 — SAFE 0으로 통과한 가져오기는 바로 들어가고, 프롬프트 인젝션과 자격 증명 유출을 숨긴 스킬은 BLOCK 100으로 막혀 전체 근거 리포트를 보여 줘요" /></p>

스킬은 에이전트가 그대로 따르는 지시와 스크립트라서, 에이전트에 닿기 전에 앱이 먼저 검사해요.
스킬 안의 어떤 것도 실행하지 않으며, 파일 내용은 컴퓨터 밖으로 나가지 않아요(GitHub에서 가져올 때만 GitHub API에 저장소 공개 정보를 물어봐요).

**모든 스킬 카드에 붙는 판정 배지**

<p align="center"><img src="docs/screenshots/ko/security-badges.png" width="860" alt="SAFE 0, CAUTION 35, BLOCK 100 배지가 붙은 라이브러리 카드" /></p>

**보안 검사 리포트 — SAFE 0 / 100**

<p align="center"><img src="docs/screenshots/ko/security-report-safe.png" width="860" alt="엔진 칩과 룰 수가 보이는 SAFE 0 보안 검사 리포트" /></p>

**CAUTION — 파일·줄·룰 ID·조치가 붙은 탐지 목록**

<p align="center"><img src="docs/screenshots/ko/security-report-caution.png" width="860" alt="받아서 바로 셸로 넘기기와 수상한 전송 목적지가 나온 CAUTION 35 리포트" /></p>

**CAUTION 가져오기 게이트 — 확인 후 가져오기**

<p align="center"><img src="docs/screenshots/ko/security-import-caution.png" width="860" alt="CAUTION 스킬을 확인하라고 묻는 가져오기 대화상자" /></p>

**BLOCK 가져오기 게이트 — 근거와 함께 막힘**

<p align="center"><img src="docs/screenshots/ko/security-import-block.png" width="860" alt="지침 무시와 자격 증명 접근 탐지가 나온 BLOCK 100 가져오기 게이트" /></p>

**막힌 설치 게이트 — 체크박스로 한 번 더 확인**

<p align="center"><img src="docs/screenshots/ko/security-install-block.png" width="860" alt="근거와 확인 체크박스가 있는 차단 설치 게이트" /></p>

### 선택형 2차 검사 — NVIDIA SkillSpector Deep Scan

내장 Rust 검사와는 별개로, 외부 [NVIDIA SkillSpector](https://github.com/NVIDIA/SkillSpector) CLI가 설치되어 있으면 보안 리포트와 스킬 화면에 **심층 검사 (SkillSpector)** 버튼이 나타나요. 앱에 함께 들어 있지 않고, 누를 때만 실행돼요. CLI가 없으면 버튼이 설치 명령을 복사해 줘요.

```bash
uv tool install --python 3.13 skillspector
```

CLI에 AI 제공자와 API 키를 설정해 주세요. 그 설정에 따라 SkillSpector가 스킬 내용을 외부 AI 서비스로 보낼 수 있어요. 결과(위험 점수 0~100, 심각도, 탐지 목록)는 내장 리포트 위에 **별도의 결과**로 표시되고, 내장 판정(SAFE / CAUTION / BLOCK)이나 배지 점수는 바꾸지 않아요. 30초를 넘기면 검사를 중단해요.

**내장 판정과 따로 표시되는 심층 검사(SkillSpector) 결과**

<p align="center"><img src="docs/screenshots/ko/skillspector-deep-scan.png" width="860" alt="내장 mcp-firewall CAUTION 35 리포트 위에 SkillSpector 심층 검사 결과(위험 점수 77/100, 높음, 탐지 1건)가 따로 표시된 보안 검사 화면" /></p>

### 탐지 엔진 6개, 룰 65개

| 엔진 | 룰 | 무엇을 찾나요 |
|---|---:|---|
| 프롬프트 인젝션·숨긴 지시 | 12 | 지침 무시, 가짜 시스템 프롬프트, 사용자에게 숨기라는 지시, 자격 증명 접근 지시, 주석·마크업·보이지 않는 문자·양방향 문자로 숨긴 글, MCP 도구 설명 오염(`PI-012`) |
| 난독화 | 10 | 동적 코드 실행, 인코딩했다가 푼 페이로드, 들어 있는 실행 파일, 이스케이프·공백 뒤에 숨긴 코드 |
| 설치 훅·공급망 | 14 | npm 설치 훅, `setup.py` 설치 시 코드 실행, 받아서 바로 셸로 넘기는 명령, 위험한 CI 워크플로, 타이포스쿼팅, 레지스트리 밖 의존성, 의존성 소스 리디렉션(`SC-014`) |
| 정보 유출 | 4 | 자격 증명 저장소, 수상한 전송 목적지(웹훅·터널·붙여넣기 사이트·공인 IP), 자격 증명 → 전송 사슬 |
| 셸 실행·격리 우회 | 11 | 프로세스 실행, 넓은 파일 접근, 파괴적인 명령, 지속성, 리버스 셸, 권한 상승·격리 우회, 과도한 권한 요구(`SE-011`) |
| 신뢰 신호 | 14 | 저장소 나이, 스타, 커밋 기록, 라이선스, 포크, npm/PyPI 평판 — GitHub·레지스트리 정보가 있을 때만 보고, 내 컴퓨터 파일이면 건너뜀 |
| **합계** | **65** | |

62개 룰은 `mcp-firewall` v0.1.0에서 옮겨 와 일부를 다듬었고, Skills-Library 자체 룰 3개는 이래요.

- `PI-012` **MCP 도구 설명 오염**(높음) — 도구 설명에 숨은 지시로 호출 전에 에이전트를 몰래 조작해요.
- `SC-014` **의존성 소스 리디렉션**(중간) — 패키지 레지스트리 우회(`--index-url`, `--registry`)와 Git 직접 의존성이에요.
- `SE-011` **과도한 권한 요구**(중간) — 관리자(root) 권한이나 홈·루트 디렉터리 전체 접근을 요구해요.

### 판정과 점수

| 판정 | 점수 | 뜻 | 앱이 하는 일 |
|---|---|---|---|
| **SAFE** | 0~9 | 중간 이상 탐지 없음 | 라이브러리에 바로 넣어요 |
| **CAUTION** | 10~49 | 한 번 볼 만한 탐지가 있거나, 다 읽지 못한 검사 | 탐지 내용을 보여주고 **가져오지 않기** / **확인하고 가져오기**를 기다려요 |
| **BLOCK** | 50~100 | 치명 등급 탐지가 있거나 50점 이상 | 기본으로 막아요 — 그래도 가져오거나 설치하려면 체크박스로 한 번 더 확인해야 해요 |

탐지마다 심각도 가중치를 더해요: **치명 50 · 높음 25 · 중간 10 · 낮음 3 · 참고 0**.
치명 등급이 하나라도 있으면 BLOCK이고, 중간 이상 탐지가 있으면 최소 CAUTION이에요. 같은 룰이 여러 번 걸리면 한 건마다 25%씩, 룰 가중치의 두 배까지 더해요.
신뢰 신호는 최대 20점까지만 더해서 혼자서는 BLOCK을 만들지 못해요.
다 읽지 못한 검사(2MB를 넘는 파일, 파일 5,000개 · 80MB 초과, 읽지 못한 파일)는 SAFE가 되지 않아요.

### 가져오기 게이트, 설치 게이트, 근거

- **가져오기 게이트** — GitHub 주소, 폴더, ZIP / `.skill`, `.md` 파일 하나, 끌어다 놓기, 공유 코드 모두 저장하기 직전에 검사해요.
  **SAFE**는 바로 들어오고, **CAUTION**은 탐지 내용을 보여주고 확인을 기다려요.
  **BLOCK**은 기본으로 막고 근거(파일 · 줄 · 룰 ID · 설명 · 고치는 법)를 보여줘요. 그래도 가져오려면 체크박스로 한 번 더 확인해야 해요.
- **설치 게이트** — 마지막 검사가 BLOCK인 스킬을 에이전트에 설치하거나 Claude 앱용 ZIP으로 내보내려 하면 같은 경고와 체크박스가 먼저 떠요.
  전체 설치, 업데이트 모두 적용, 자동 동기화는 BLOCK 스킬을 건너뛰고 어떤 스킬인지 알려줘요.
- **배지와 근거** — 스킬 카드와 스킬 화면에 판정과 점수가 보여요. 누르면 탐지 건마다 룰, 파일과 줄, 걸린 글자, 왜 위험한지,
  어떻게 고치는지를 보여주고, 고친 뒤에는 **재스캔**을 눌러 다시 검사해요. 내용이 바뀐 스킬은 백그라운드에서 다시 검사해요.

이미 컴퓨터에 있던 스킬(첫 실행 때 가져오기, 설치 위치에서 가져오기, 고친 설치본 가져오기)은 막지 않아요. 가져온 직후에 검사해서 배지를 달아요.
정적 검사는 위험을 줄여 주지만 보증은 아니에요 — 설치하는 스킬은 직접 한 번 읽어 보세요.

`cargo test --workspace`는 엔진과 함께 옮겨 온 원본의 룰 케이스와 픽스처(`crates/core/tests/fixtures/mcp-firewall` — 읽기만 하는 무해한 본보기)를 돌려요.

## 내려받기

**[⬇ 최신 버전 내려받기](https://github.com/cheapbutsimilar/Skills-Library/releases/latest)** — **Windows 10/11 (x64)**, **macOS 11 Big Sur 이상 (Apple Silicon·Intel)**을 지원해요.

| 플랫폼 | 파일 | 설치 |
|---|---|---|
| Windows | `…_x64-setup.exe` | 설치 파일을 실행해요 |
| macOS | `…_universal.dmg` | 열어서 **Skills Library**를 **응용 프로그램** 폴더로 끌어다 놓아요 |

앱이 새 버전을 자동으로 확인하고, 설치하기 전에 물어봐요. 설치 파일은 이 저장소의 공개
[릴리스 워크플로](.github/workflows/release.yml)가 만들고, 자동 업데이트는 모두 앱의 업데이트 서명으로 검증해요.

### 패치노트와 업데이트 알림

새 버전이 있으면 설치하기 전에 릴리스 노트를 먼저 보여줘요. **지금 업데이트**를 누르면 설치하고 다시 시작하며, **나중에**를 누르면 아무것도 설치하지 않은 채 닫혀요. 지난 릴리스의 변경 사항은 **일반 › 패치노트 보기**에서 최신순으로 읽을 수 있어요(GitHub 릴리스에서 가져와요).

**일반 › 패치노트 보기 — 이전 릴리스의 변경 사항**

<p align="center"><img src="docs/screenshots/ko/patch-notes.png" width="860" alt="v0.1.25의 릴리스 노트가 펼쳐지고 v0.1.24가 아래에 접힌 채로 보이는 패치노트 대화상자" /></p>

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

- **라이브러리** — 스킬(`SKILL.md`가 든 폴더)을 모아 두고 검색·태그·즐겨찾기·내가 만든 카테고리로 정리해요.
- **어디든 설치** — Claude Code, Codex, Gemini CLI, Grok Build, Antigravity, Cursor, Windsurf, 프로젝트 폴더에 설치·업데이트·제거해요.
  한 곳씩 해도 되고, **켜진 에이전트 전부에 한 번에** 설치할 수도 있어요.
  반대로 **에이전트(설치 위치) 하나를 골라 라이브러리 스킬을 전부** 넣을 수도 있어요 — 설치 위치 화면의 **에이전트에 전체 설치**나
  에이전트 카드의 **n개 설치** 버튼을 누르면 설치 안 된 것과 업데이트가 있는 것만 채우고, 그 자리에서 따로 고친 설치본은 그대로 둬요.
- **동기화** — 설치할 때 내용 해시를 기록해 두고, 라이브러리와 설치본 중 어느 쪽이 바뀌었는지 알려줘요.
  자동 동기화를 켜 두면(기본) 라이브러리에서 고친 내용이 설치된 곳에 바로 퍼져요. 설치 위치에서 따로 고친 건 건드리지 않아요.
- **고르기 전에 차이 비교** — 설치본이 라이브러리와 다르면 **비교**를 눌러 라이브러리 원본과 설치본의 차이를
  파일·줄 단위로 보고, 같은 화면에서 설치본으로 갱신할지 라이브러리로 되돌릴지 골라요.
- **GitHub에서 가져오기** — 저장소나 하위 폴더 주소(`https://github.com/owner/repo`, `…/tree/branch/path`)를 붙여 넣으면
  `SKILL.md`가 있는 폴더를 내려받아 검사한 뒤 라이브러리에 바로 넣어요. 폴더·ZIP·`.skill` 파일은 물론 `.md` 파일 하나만으로도 가져올 수 있고(머리말이 없으면 파일 이름·첫 문단으로 채워요), 창에 끌어다 놓아도 돼요.
  처음 켜면 이미 설치된 스킬을 라이브러리로 복사해 와요(원본은 그대로).
  라이브러리 헤더의 **가져오기** 묶음에는 **폴더**, **Markdown**(ZIP·`.skill`·`.md`), **JSON**(백업), **링크·코드**(GitHub 주소·공유 코드·공유 링크) 버튼이 있어요.
- **가져오기·설치 전 보안 게이트키퍼** — 모든 스킬을 앱에 내장된 **[mcp-firewall](https://github.com/cheapbutsimilar/mcp-firewall)의 Rust 포팅**(엔진 6개 · 룰 65개, 제로 실행·오프라인, Node.js 불필요)으로
  정적 검사해서 **SAFE / CAUTION / BLOCK**과 0~100 위험 점수로 판정해요. NVIDIA의 `skillspector` CLI가 설치되어 있으면 **심층 검사 (SkillSpector)**로 AI 기반 2차 검사도 따로 볼 수 있어요. [보안 게이트키퍼](#보안-게이트키퍼)를 보세요.
- **업데이트 전 패치노트** — 새 버전을 확인하면 설치하기 전에 릴리스 노트와 **지금 업데이트** / **나중에**를 보여줘요. 지난 릴리스의 변경 사항은 **일반 › 패치노트 보기**에 있어요. [패치노트와 업데이트 알림](#패치노트와-업데이트-알림)을 보세요.
- **다중 선택·일괄 삭제** — 카드의 체크박스를 누르거나 라이브러리 그리드에서 선택 박스를 끌어(Shift로 추가, Ctrl/⌘로 토글) 여러 스킬을 고른 뒤, 확인 창을 거쳐 한 번에 지워요. [다중 선택, 드래그 박스 & 휴지통](#다중-선택-드래그-박스--휴지통)을 보세요.
- **휴지통·원클릭 복원** — 지운 스킬은 **휴지통 (n)** 탭으로 가고, 거기서 한 번에 복원하거나 영구 삭제해요. 설치본과 심링크는 기본으로 유지돼요. [다중 선택, 드래그 박스 & 휴지통](#다중-선택-드래그-박스--휴지통)을 보세요.
- **공유 코드로 주고받기** — 라이브러리에서 카드를 골라 둔 채 **공유**를 누르면 고른 스킬이 미리 선택되고 목록 맨 위에 나와요(아무것도 안 골랐으면 전체로 시작해요). `AB3K9MZ` 같은 7자리 코드와 링크가 나와요.
  다른 컴퓨터에서는 **가져오기**에 코드나 링크를 붙여 넣기만 하면 같은 스킬이 그 라이브러리에 들어와요.
  검사·중복 처리는 ZIP 가져오기와 똑같고, 묶음은 2MB까지·30일 뒤 자동 만료예요.
- **JSON 백업** — **내보내기 › JSON**은 고른 스킬(또는 전체)을 SHA-256 체크섬이 든 `.json` 파일 하나로 내 컴퓨터에 저장해요. 알려진 모양의 토큰과 홈 폴더 경로는 가려요. **가져오기 › JSON**은 파일을 검증하고 스킬마다 보안 검사한 뒤, 겹치는 스킬을 **건너뛰기 / 덮어쓰기 / 사본으로 추가** 중에 고르는 미리보기를 먼저 보여줘요.
- **새 스킬** — 사이드바 아래 **새 스킬 +**로 빈 스킬을 만들어요. <kbd>Ctrl+N</kbd>(macOS는 <kbd>⌘N</kbd>)은 **가져오기 → 링크·코드**를 열어요.
- **편집** — 양식(name·description·본문) 또는 SKILL.md 원본으로 고치고, 스크립트·참고 문서 같은 다른 파일도 편집해요.
  저장하기 전에 규칙(이름 64자·소문자·하이픈, 설명 1024자, XML 태그 금지 …)을 실시간으로 검사해요.
- **Claude 앱** — claude.ai·Claude 데스크톱은 스킬 폴더가 없어서 ZIP으로 올려요. 버튼 한 번으로 ZIP을 만들고,
  내보낸 뒤 라이브러리가 바뀌면 다시 올리라고 알려줘요.
- **정리** — 이름이 같은데 내용이 다른 스킬은 남길 버전을 하나 골라 라이브러리와 설치된 곳 전부를 맞추고,
  예전 Codex 위치(`~/.codex/skills`)의 스킬은 현 위치(`~/.agents/skills`)로 옮겨요. 내용을 섞지 않고, 밀려난 버전은 휴지통에 백업해요.
- **안전** — 지우거나 덮어쓰는 건 모두 휴지통 폴더로 옮겨요. 실수해도 되살릴 수 있어요.
- **어디서든 검색** — <kbd>Shift+Alt+F</kbd>(macOS는 <kbd>⌥⇧F</kbd>)로 창을 열고 바로 검색해요. 트레이에 머물면서 새 스킬이 생기면 알려줘요.
- **한국어·영어** — 운영체제 언어를 따라가고, **일반 › 언어**에서 바꿀 수 있어요.

### 화면

**라이브러리 — 검색·태그·즐겨찾기와 모든 스킬의 판정 배지**

<p align="center"><img src="docs/screenshots/ko/library.png" width="860" alt="라이브러리" /></p>

**개요 — 라이브러리와 설치 위치 상태, 할 일 목록**

<p align="center"><img src="docs/screenshots/ko/overview.png" width="860" alt="개요" /></p>

**모든 에이전트에 설치 — 스킬 하나**

<p align="center"><img src="docs/screenshots/ko/skill-install.png" width="860" alt="설치" /></p>

**링크·코드로 가져오기**

<p align="center"><img src="docs/screenshots/ko/github-import.png" width="860" alt="가져오기" /></p>

**7자리 코드로 공유**

<p align="center"><img src="docs/screenshots/ko/share.png" width="860" alt="공유" /></p>

**설치 위치**

<p align="center"><img src="docs/screenshots/ko/targets.png" width="860" alt="설치 위치" /></p>

**테마**

<p align="center"><img src="docs/screenshots/ko/look.png" width="860" alt="테마" /></p>

## 검색·편집·파일

<p align="center"><img src="docs/assets/library-search-edit.gif" width="860" alt="라이브러리에서 검색해 api-docs를 열고, 짧은 설명을 양식에서 다시 써 넣으면 검사 카드가 문제 없음으로 바뀌고, 저장한 뒤 파일 탭에서 함께 들어 있는 스크립트를 열어요" /></p>

- **검색과 필터** — 검색창은 입력하는 대로 이름·설명·태그를 찾아요. 필터 탭으로 *전체*, *설치됨*, *설치 안 됨*, *할 일*, *문제*, *휴지통 (n)*을 고르고, 태그 칩으로 태그별로 걸러요. 이름순·최근 수정순으로 정렬하고, 즐겨찾기는 항상 위에 와요.
- **양식 또는 원본으로 편집** — 양식에서 `name`, `description`, 마크다운 본문을 고치거나 **원본**으로 바꿔 머리말까지 포함한 `SKILL.md` 전체를 편집해요.
- **실시간 검사** — 입력하는 동안 **검사** 카드가 규칙을 다시 확인해요. 이름은 소문자·숫자·하이픈(64자까지), description은 무엇을 하고 언제 쓰는지 담아야 하고(20자 미만·1024자 초과면 경고), XML 태그를 쓸 수 없으며, 본문은 비어 있으면 안 돼요. 저장은 한 번에 되고, 자동 동기화가 켜져 있으면 따로 고치지 않은 설치본에도 바로 반영돼요.
- **파일** — 스킬은 폴더예요. **파일** 탭에 `SKILL.md`와 함께 들어 있는 스크립트·참고 문서·템플릿이 보이고, 텍스트 파일은 편집기로 열거나 **새 파일**로 추가하고, 필요 없는 파일은 휴지통으로 보낼 수 있어요.

**스킬 편집 — 양식, 실시간 검사, 저장**

<p align="center"><img src="docs/screenshots/ko/skill-edit.png" width="860" alt="스킬 편집" /></p>

**함께 들어 있는 파일 — SKILL.md, 스크립트, 참고 문서**

<p align="center"><img src="docs/screenshots/ko/skill-files.png" width="860" alt="파일" /></p>

## 차이 비교와 업데이트

<p align="center"><img src="docs/assets/compare-diff.gif" width="860" alt="개요에 설치본이 바뀐 스킬이 보이고, 비교를 누르면 라이브러리 원본과 설치본의 줄 단위 차이가 열려요. 덮어쓰기로 설치본을 맞추고, 업데이트로 다른 에이전트의 설치본도 최신으로 만들어요" /></p>

- **에이전트별 상태를 한 화면에** — **개요**의 할 일 목록에 *설치본이 더 최신*(또는 *라이브러리가 더 최신*), *업데이트 있음*, 에이전트에만 있는 스킬(*라이브러리에 없음*)이 각각 어떤 동작으로 해결되는지와 함께 나와요.
- **고르기 전에 비교** — **비교**를 누르면 라이브러리 원본(빨간 `−`)과 설치본(초록 `+`)을 파일별·줄별로 보여줘요. 한쪽에만 있는 파일도 함께 나와요.
- **어느 쪽을 고를지** — 같은 화면에서 **설치본으로 갱신**을 누르면 고친 설치본이 라이브러리로 들어오고(설치본 → 라이브러리), **라이브러리로 되돌리기**를 누르면 설치본을 원본으로 바꿔요(라이브러리 → 설치본). 더 최신인 쪽으로 맞추는 버튼이 강조되고, 더 최신이거나 더 긴 내용을 밀어내려 하면 한 번 더 확인해요. 어느 쪽을 골라도 밀려나는 내용은 휴지통에 백업돼요.
- **업데이트 있음** — 라이브러리가 설치본보다 새로우면 **업데이트**(또는 개요의 **업데이트 n개 모두 적용**)가 새 버전을 밀어 넣고, 자동 동기화가 켜져 있으면 저절로 반영돼요.

**차이 비교 — 라이브러리 원본과 설치본**

<p align="center"><img src="docs/screenshots/ko/diff.png" width="860" alt="차이 비교" /></p>

## 다중 선택, 드래그 박스 & 휴지통

<p align="center"><img src="docs/assets/library-multi-trash.gif" width="860" alt="스킬 카드 네 개 위로 보라색 선택 박스를 끌어 고르고, &quot;스킬 4개를 휴지통으로 이동할까요?&quot; 확인 창을 거쳐 휴지통으로 옮긴 뒤, 휴지통 (4) 탭에서 한 스킬을 복원해요" /></p>

- **박스로 끌어 고르기, 체크박스로 고르기** — 라이브러리 페이지의 빈 곳 어디서든(헤더·툴바 여백·마진·거터) 끌면 박스가 닿는 카드를 모두 골라요. 그냥 누르면 카드가 열려요. Shift로 추가, Ctrl/⌘로 토글하고, 이 키를 누른 채로는 카드 위에서 끌어도 같은 박스가 시작돼요.
- **즐겨찾기와 카테고리** — 카드에 마우스를 올려 ☆를 누르거나, 우클릭해서 즐겨찾기·카테고리·선택·휴지통으로 이동을 골라요. 상태 탭 아래 바에서 카테고리를 만들고, 카드를 카테고리로 끌어다 놓거나 우클릭 메뉴, 선택 바의 일괄 이동으로 분류해요. 카테고리는 상태 탭·검색·태그와 함께 걸러져요. 카테고리를 삭제해도 스킬은 남아 미분류가 돼요. JSON 백업에는 카테고리가 들어가지 않아요.
  카드의 체크박스를 눌러도 되고, Shift를 누른 채 누르면 범위를 골라요. 선택 중일 때는 카드를 그냥 눌러도 열리지 않고 선택이 토글돼요.
- **선택 바** — 라이브러리 아래에 **n개 선택됨 · 전체 선택 · 선택 해제 · 지우기**가 나타나요.
- **확인 후 일괄 삭제** — **지우기**를 누르면 스킬 이름이 나열된 *“스킬 n개를 휴지통으로 이동할까요?”* 확인 창이 떠요.
  활성 앱에서 이 도구가 설치한 미수정 설치본도 같이 제거하는 체크박스를 고를 수 있어요. 지워지는 게 아니라 휴지통으로 옮겨지고, 토스트가 휴지통을 알려줘요.
- **휴지통 탭** — **휴지통 (n)** 필터에 지운 스킬과 삭제 시각이 보여요. **복원**을 누르면 라이브러리로 한 번에 돌아오고, **영구 삭제**(또는 **휴지통 비우기**)는 원본과 휴지통 기록을 되돌릴 수 없이 지워요.
  복원할 이름의 스킬이 이미 라이브러리에 있으면 덮어쓰지 않고, 이름을 바꾼 뒤 복원하라고 알려줘요.
- **라인 이펙트** — 선택된 카드에는 보라색 테두리와 부드러운 링(`#7C6BFF`)이 생기고, 선택 중에는 체크박스가 항상 보여서 무엇이 옮겨질지 한눈에 알 수 있어요.

**드래그 박스·체크박스로 카드 고르기**

<p align="center"><img src="docs/screenshots/ko/select-bar.png" width="860" alt="스킬 카드 네 장을 고르고 선택 바가 나타난 화면" /></p>

**휴지통 (n) — 복원·영구 삭제**

<p align="center"><img src="docs/screenshots/ko/trash.png" width="860" alt="복원과 영구 삭제가 있는 휴지통 탭의 스킬 목록" /></p>

## 원클릭 동기화 & 스킬 건강

<p align="center"><img src="docs/assets/one-click-sync.gif" width="860" alt="스킬 하나를 열어 &quot;7곳에 모두 설치&quot;를 누르면 Claude Code, Codex, Gemini CLI, Grok Build, Antigravity, Cursor, Windsurf가 모두 &quot;최신&quot;이 되고, 이어서 스킬 건강 리포트를 확인해요" /></p>

- **n곳에 모두 설치** — 스킬의 **설치** 탭이 설치 안 됐거나 업데이트가 있는 켜진 설치 위치 수를 세고, 버튼 한 번으로 전부에 설치해요.
  각 행이 **설치 안 됨**에서 **최신**으로 바뀌고, 어느 에이전트에 설치했는지 토스트로 알려줘요.
- **원본 하나, 여러 에이전트** — 같은 스킬이 Claude Code(`~/.claude/skills`), Codex(`~/.agents/skills`), Gemini CLI, Grok Build, Antigravity, Cursor, Windsurf에 들어가고, 이후 수정은 자동 동기화로 모든 설치본에 퍼져요.
- **그다음엔 비용 확인** — **스킬 건강** 화면이 설치된 스킬이 매 세션 잡아먹는 컨텍스트 고정비(추정), Claude Code 로그에서 읽은 실제 발동 횟수, 오래 안 쓴 스킬, 비대한 description을 한눈에 보여줘요.
  값어치가 없는 스킬은 보관하고 언제든 복원할 수 있어요. 자세한 내용은 [스킬 건강 리포트](#스킬-건강-리포트-skill-health-report)에 있어요.

**7곳에 모두 설치 — 한 번에**

<p align="center"><img src="docs/screenshots/ko/skill-install-all.png" width="860" alt="7곳에 모두 설치한 뒤 모든 설치 위치가 최신이 된 스킬 화면" /></p>

**스킬 건강 리포트**

<p align="center"><img src="docs/screenshots/ko/health.png" width="860" alt="컨텍스트 고정비·발동 횟수·오래 안 쓴 스킬·description 압축 제안이 보이는 스킬 건강 리포트" /></p>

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

경로가 다르면 **설치 위치 › 경로 바꾸기**로 맞춰 주세요. **프로젝트 추가**를 누르면 프로젝트 폴더를 고르고, 고른 에이전트의 위 경로를 추가해요.

## 동기화 상태

| 상태 | 뜻 | 할 수 있는 일 |
|---|---|---|
| 최신 | 라이브러리와 같아요 | 제거 |
| 업데이트 있음 | 라이브러리가 더 새로워요 | 업데이트 (자동 동기화가 켜져 있으면 저절로) |
| 설치본이 더 최신 · 라이브러리가 더 최신 · 양쪽 내용 다름 | 설치본이 라이브러리와 달라요 — 설치 위치에서 고쳤거나, 둘 다 고쳤거나, 이 앱이 설치하지 않은 같은 이름의 스킬이에요. 어느 쪽이 더 최신인지는 파일 수정 시각으로 판단해요 | 비교 · 설치본으로 갱신(설치본 → 라이브러리) · 라이브러리로 되돌리기(라이브러리 → 설치본) — 어느 쪽이든 밀려나는 쪽은 휴지통에 백업 |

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
- **오래 안 쓴 스킬** — 켜진 설치 위치에 설치돼 있고, 기준 기간보다 오래됐는데, 그 기간 동안 한 번도 안 불린 스킬이에요 (기본 30일, 60·90일 선택 가능). 배지 툴팁과 스킬 화면에 실제 값과 기준을 나란히 보여줘요.
  개요 맨 위에 요약이 나와요: 컨텍스트 X.Xk tok(추정)/세션 · 최근 30일 발동 N회 · 오래 안 쓴 스킬 M개 · 정리 시 Y.Yk tok 절약.
- **원클릭 보관, 언제든 복원** — 보관은 스킬을 라이브러리 폴더의 `_archive/<이름>/`으로 **옮기는** 거예요. 지우지 않아요.
  이 앱이 설치했고 그 뒤로 바뀌지 않은 설치본은 휴지통으로 옮기고, 설치 위치에서 따로 고친 설치본은 그대로 둬요 (어디에 남았는지 알려줘요).
  **복원**하면 라이브러리로 되돌리고, 치웠던 곳에 다시 설치해요. 다른 것을 덮어쓰지 않아요.
- **비대한 description** — 기준(기본 1024자)을 넘는 description에는 압축 제안을 보여줘요: 첫 문장과 "언제 쓰는지" 문장만 추려 낸 초안이에요.
  제안일 뿐이에요 — 파일을 대신 고치지 않아요.

화면의 표는 고정비·30일·90일 발동·마지막 발동·상태로 정렬할 수 있어요.
추정식, 로그 형식, 제한은 [docs/SKILL-HEALTH.md](docs/SKILL-HEALTH.md)에 있어요.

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
docs/assets/        README 데모 GIF (한눈에 보기, 보안 게이트키퍼, 검색·편집, 차이 비교, 다중 선택·휴지통, 원클릭 동기화)
docs/screenshots/   README 정적 스크린샷 (영어는 루트, 한국어는 ko/)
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

## 크레딧

**만든 도구** — `Pickle` · `OpenAI Codex`

**보안 엔진과 참고**

- [`mcp-firewall`](https://github.com/cheapbutsimilar/mcp-firewall) — 내장 Rust 보안 룰 65개 가운데 62개의 원본이에요(네이티브 검사 엔진으로 옮겨 왔어요).
- [NVIDIA SkillSpector](https://github.com/NVIDIA/SkillSpector)(Apache 2.0) — 선택형 Deep Scan CLI 연동과 추가 보안 룰 참고에 썼어요.
