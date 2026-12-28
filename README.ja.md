<div align="center">

# Skills Library

**すべてのエージェントスキルを一か所に — アプリに組み込まれたセキュリティゲートキーパーと一緒に。**

[![Built-in Security Gatekeeper — mcp-firewall · native Rust engine](https://img.shields.io/badge/Built--in%20Security%20Gatekeeper-mcp--firewall%20%C2%B7%20native%20Rust%20engine-7C6BFF?style=for-the-badge&labelColor=18181B)](#セキュリティゲートキーパー)

[![6 エンジン — 65 ルール](https://img.shields.io/badge/6%20%E3%82%A8%E3%83%B3%E3%82%B8%E3%83%B3-65%20%E3%83%AB%E3%83%BC%E3%83%AB-10B981?style=for-the-badge&labelColor=18181B)](#セキュリティゲートキーパー)
[![ゼロ実行 — オフライン · Node.js 不要](https://img.shields.io/badge/%E3%82%BC%E3%83%AD%E5%AE%9F%E8%A1%8C-%E3%82%AA%E3%83%95%E3%83%A9%E3%82%A4%E3%83%B3%20%C2%B7%20Node.js%20%E4%B8%8D%E8%A6%81-7C6BFF?style=for-the-badge&labelColor=18181B)](#セキュリティゲートキーパー)
[![判定 — SAFE 0–9 · CAUTION 10–49 · BLOCK 50–100](https://img.shields.io/badge/%E5%88%A4%E5%AE%9A-SAFE%200%E2%80%939%20%C2%B7%20CAUTION%2010%E2%80%9349%20%C2%B7%20BLOCK%2050%E2%80%93100-FF453A?style=for-the-badge&labelColor=18181B)](#セキュリティゲートキーパー)

Claude・Claude Code・Codex・Gemini CLI・Grok Build・Antigravity・Cursor・Windsurf の**エージェントスキルを一か所で管理するデスクトップアプリ**です。
スキルの原本をライブラリに置き、必要な場所へインストールし、編集するとインストール先にもすぐ反映されます。

[English](README.md) | [한국어](README.ko.md) | **日本語** | [简体中文](README.zh-CN.md)

</div>


## 概要

<p align="center"><img src="docs/assets/hero-overview.gif" width="860" alt="全体デモ：ライブラリで検索してスキルを選んで開き、プロンプトインジェクションを隠した GitHub からの取り込みが BLOCK 100 で止まり、7 か所にすべてインストールを押すとすべてのエージェントが最新になります" /></p>

中心となる流れを落ち着いて一巡りするデモです — すべての画面は実際のダッシュボードです。

1. **ライブラリ** — 検索して、ドラッグで選んで、スキルを開く → [検索・編集・ファイル](#検索編集ファイル)
2. **セキュリティゲート** — プロンプトインジェクションと認証情報の流出を隠した GitHub からの取り込みが、根拠レポートとともに **BLOCK 100** で止まる → [セキュリティゲートキーパー](#セキュリティゲートキーパー)
3. **ワンクリック同期** — **7 か所にすべてインストール**で Claude Code・Codex・Gemini CLI・Grok Build・Antigravity・Cursor・Windsurf に一括で入る → [ワンクリック同期 & スキル健康](#ワンクリック同期--スキル健康)

## セキュリティゲートキーパー

**内蔵セキュリティゲートキーパー（Built-in Security Gatekeeper）— [`mcp-firewall`](https://github.com/cheapbutsimilar/mcp-firewall) ネイティブ Rust エンジン。**

スキャナーは `mcp-firewall` v0.1.0 を Rust に移植してアプリの中（`crates/core/src/security`）に組み込んだものです。Node.js も追加のランタイムも不要、追加インストールもありません。
スキル内のものを一切実行しない**ゼロ実行（zero-execution）・オフライン**の事前チェックで、**6 エンジン・65 ルール**（mcp-firewall から移植した 62 ルール + Skills-Library 独自の 3 ルール）がスキルをエージェントに届く前に検査します。

<p align="center"><img src="docs/assets/hero-security-gate.gif" width="860" alt="内蔵セキュリティゲートキーパー — SAFE 0 で通った取り込みはそのまま入り、プロンプトインジェクションと認証情報の流出を隠したスキルは BLOCK 100 で止まり、根拠レポートを表示します" /></p>

スキルはエージェントがそのまま従う指示とスクリプトなので、エージェントに届く前にアプリが検査します。
スキル内のものは一切実行せず、ファイルの内容が PC の外に出ることもありません（GitHub から取り込むときだけ、GitHub API にリポジトリの公開情報を問い合わせます）。

**すべてのスキルカードに付く判定バッジ**

<p align="center"><img src="docs/screenshots/security-badges.png" width="860" alt="SAFE 0・CAUTION 35・BLOCK 100 のバッジが付いたライブラリカード" /></p>

**セキュリティスキャンレポート — SAFE 0 / 100**

<p align="center"><img src="docs/screenshots/security-report-safe.png" width="860" alt="エンジンチップとルール数が表示された SAFE 0 のスキャンレポート" /></p>

**CAUTION — ファイル・行・ルール ID・対処付きの検出**

<p align="center"><img src="docs/screenshots/security-report-caution.png" width="860" alt="パイプ実行と不審な送信先が検出された CAUTION 35 レポート" /></p>

**CAUTION 取り込みゲート — 確認してから取り込む**

<p align="center"><img src="docs/screenshots/security-import-caution.png" width="860" alt="CAUTION スキルの確認を求める取り込みダイアログ" /></p>

**BLOCK 取り込みゲート — 根拠とともに止める**

<p align="center"><img src="docs/screenshots/security-import-block.png" width="860" alt="指示の上書きと認証情報アクセスの検出が出た BLOCK 100 取り込みゲート" /></p>

**ブロックされたインストールゲート — チェックボックスで再確認**

<p align="center"><img src="docs/screenshots/security-install-block.png" width="860" alt="根拠と確認チェックボックスのあるインストールゲート" /></p>

### 任意の第 2 段階 — NVIDIA SkillSpector によるディープスキャン

内蔵の Rust スキャンとは別に、外部の [NVIDIA SkillSpector](https://github.com/NVIDIA/SkillSpector) CLI がインストールされている場合は、セキュリティレポートとスキル画面に **Deep Scan (SkillSpector)** ボタンが表示されます。アプリには含まれず、押したときだけ実行されます。CLI が見つからないときは、ボタンがインストールコマンドをコピーします。

```bash
uv tool install --python 3.13 skillspector
```

CLI 側で AI プロバイダーと API キーを設定してください。その設定によっては、SkillSpector がスキルの内容を外部の AI サービスへ送信することがあります。結果（リスクスコア 0〜100、深刻度、検出リスト）は内蔵レポートの上に**別の結果**として表示され、内蔵の判定（SAFE / CAUTION / BLOCK）やバッジのスコアは変えません。30 秒を超えるとスキャンを中断します。

**内蔵の判定とは別に表示されるディープスキャン（SkillSpector）の結果**

<p align="center"><img src="docs/screenshots/skillspector-deep-scan.png" width="860" alt="内蔵 mcp-firewall の CAUTION 35 レポートの上に、SkillSpector のディープスキャン結果（リスクスコア 77/100、高、検出 1 件）が別に表示されたセキュリティスキャン画面" /></p>

### 6 つの検出エンジン、65 ルール

| エンジン | ルール | 何を見つけるか |
|---|---:|---|
| プロンプトインジェクションと隠し指示 | 12 | 指示の上書き、偽のシステムプロンプト、ユーザーに隠す指示、認証情報アクセスの指示、コメント・マークアップ・不可視文字・双方向文字で隠した文、MCP ツール説明の汚染（`PI-012`） |
| 難読化 | 10 | 動的コード実行、エンコード／デコードしたペイロード、同梱された実行ファイル、エスケープや空白の後ろに隠したコード |
| インストールフックとサプライチェーン | 14 | npm インストールフック、`setup.py` のインストール時実行、ダウンロードした内容をそのままシェルに渡す処理、危険な CI ワークフロー、タイポスクワッティング、レジストリ外の依存、依存元のリダイレクト（`SC-014`） |
| 情報流出 | 4 | 認証情報ストア、不審な送信先（Webhook・トンネル・ペーストサイト・生の IP）、認証情報から送信までの連鎖 |
| シェル実行とサンドボックス回避 | 11 | プロセス実行、広範なファイルアクセス、破壊的なコマンド、永続化、リバースシェル、権限昇格・サンドボックス回避、過剰な権限要求（`SE-011`） |
| 信頼シグナル | 14 | リポジトリの年齢、スター、コミット履歴、ライセンス、フォーク、npm/PyPI の評判 — GitHub・レジストリ情報があるときだけ。ローカルファイルではスキップ |
| **合計** | **65** | |

62 ルールは `mcp-firewall` v0.1.0 から移植して一部を調整し、Skills-Library 独自の 3 ルールは次のとおりです。

- `PI-012` **MCP ツール説明の汚染**（高）— ツール説明に隠された指示で、呼び出し前にエージェントをこっそり誘導します。
- `SC-014` **依存元のリダイレクト**（中）— パッケージレジストリの上書き（`--index-url`、`--registry`）と Git の直接依存です。
- `SE-011` **過剰な権限要求**（中）— 管理者（root）権限やホーム・ルートディレクトリ全体へのアクセスを要求します。

### 判定とスコア

| 判定 | スコア | 意味 | アプリの動作 |
|---|---|---|---|
| **SAFE** | 0〜9 | 中以上の問題なし | そのままライブラリへ追加 |
| **CAUTION** | 10〜49 | 確認すべき検出がある、または全部読めなかった | 検出内容を表示して **取り込まない** / **確認して取り込む** を待つ |
| **BLOCK** | 50〜100 | 重大（critical）な検出、または 50 点以上 | 既定で止める — それでも取り込む／インストールするにはチェックボックスでの明示的な確認が必要 |

検出ごとに深刻度の重みを加算します：**重大 50 · 高 25 · 中 10 · 低 3 · 情報 0**。
重大な検出が 1 件でもあれば BLOCK、中以上の検出があれば少なくとも CAUTION です。同じルールが複数回ヒットすると 1 件ごとに 25%、ルールの重みの 2 倍まで加算します。
信頼シグナルは最大 20 点までしか加算されず、それだけで BLOCK にはなりません。
すべてを読み取れなかったスキャン（2 MB を超えるファイル、5,000 ファイル / 80 MB 超、読み取れないファイル）は SAFE になりません。

### 取り込みゲート・インストールゲート・根拠

- **取り込みゲート** — GitHub の URL、フォルダー、ZIP / `.skill`、単一の `.md` ファイル、ドラッグ＆ドロップ、共有コードはすべて保存直前にスキャンします。
  **SAFE** はそのまま、**CAUTION** は検出を表示して確認を待ち、**BLOCK** は既定で止めて根拠（ファイル · 行 · ルール ID · 理由 · 対処）を表示します。それでも取り込むにはチェックボックスでの確認が必要です。
- **インストールゲート** — 最後のスキャン結果が BLOCK のスキルをエージェントにインストールする（または Claude アプリ用 ZIP として書き出す）ときも、同じ警告とチェックボックスが先に表示されます。
  一括インストール、更新の一括適用、自動同期は BLOCK のスキルをスキップし、どのスキルかを知らせます。
- **バッジと根拠** — スキルカードとスキル画面に判定とスコアが表示されます。クリックすると検出ごとにルール、ファイルと行、該当箇所、危険な理由、対処方法を確認でき、編集後は **Rescan** で再スキャンできます。内容が変わったスキルはバックグラウンドで再スキャンされます。

すでに PC にあったスキル（初回起動時の取り込み、インストール先からの取り込み、編集済みコピーの取り込み）は止めず、取り込み直後にスキャンしてバッジを付けます。
静的スキャンはリスクを下げますが、保証ではありません。インストールするスキルはご自身でも確認してください。

`cargo test --workspace` は、エンジンと一緒に移植した上流のルールケースとフィクスチャ（`crates/core/tests/fixtures/mcp-firewall` — 読まれるだけの無害なサンプル）を実行します。

## ダウンロード

**[⬇ 最新版をダウンロード](https://github.com/cheapbutsimilar/Skills-Library/releases/latest)** — **Windows 10/11（x64）** と **macOS 11 Big Sur 以降（Apple Silicon・Intel）** に対応しています。

| プラットフォーム | ファイル | インストール |
|---|---|---|
| Windows | `…_x64-setup.exe` | インストーラーを実行します |
| macOS | `…_universal.dmg` | 開いて **Skills Library** を **アプリケーション** フォルダーへドラッグします |

インストール後は、更新を自動でチェックし、インストール前に確認します。インストーラーはこのリポジトリの公開
[リリースワークフロー](.github/workflows/release.yml) でビルドされ、自動更新はすべてアプリの更新署名で検証されます。

### パッチノートと更新の確認

新しいバージョンがあると、インストール前にリリースノートを表示します。**Update now** を押すとインストールして再起動し、**Later** を押すとインストールせずに閉じます。過去のリリースの変更点は **General › Patch Notes** から新しい順に読めます（GitHub のリリースから取得します）。

**General › Patch Notes — 過去のリリースの変更点**

<p align="center"><img src="docs/screenshots/patch-notes.png" width="860" alt="v0.1.25 のリリースノートが開き、v0.1.24 が下に折りたたまれて表示された Patch Notes ダイアログ" /></p>

> **Windows SmartScreen の警告について** — インストーラーにはまだ有償のコード署名証明書がないため、初回実行時に
> 「Windows によって PC が保護されました」と表示されることがあります。**詳細情報 → 実行** をクリックしてください。

> **macOS Gatekeeper（「開発元が未確認」）について** — まだ Apple の公証（notarization）を受けていないため、初回起動がブロックされることがあります。
> **アプリケーション** フォルダーで **Skills Library を右クリック（または Control + クリック）→「開く」** を選び、ダイアログでもう一度 **「開く」** をクリックしてください。初回のみ必要です。
> 「壊れているため開けません」と表示される場合は、ターミナルでダウンロードの隔離属性を削除してから開き直してください。
>
> ```bash
> xattr -cr "/Applications/Skills Library.app"
> ```

## 機能

- **ライブラリ** — スキル（`SKILL.md` を含むフォルダー）を集め、検索・タグ・お気に入り・自分で作るカテゴリで整理します。
- **どこへでもインストール** — Claude Code、Codex、Gemini CLI、Grok Build、Antigravity、Cursor、Windsurf、プロジェクトフォルダーに
  インストール・更新・削除できます。1 か所ずつでも、**有効なエージェントすべてにワンクリック**でも可能です。
  逆に、**インストール先を 1 つ選んでライブラリのスキルをまとめて**入れることもできます — インストール先画面の
  **エージェントにまとめてインストール**、または各エージェントのカードの **n 個インストール** ボタンです。未インストールと更新のあるものだけを入れ、
  その場で編集されたコピーには触れません。
- **同期** — インストール時に内容のハッシュを記録し、ライブラリとインストール先のどちらが変更されたかを判別します。
  自動同期（既定でオン）では、ライブラリでの編集がすべてのコピーにすぐ反映されます。インストール先で直接編集されたものには触れません。
- **選ぶ前に差分を確認** — インストール先がライブラリと異なるときは **比較** を開き、ライブラリの原本とインストール先の差分を
  ファイル・行単位で確認して、同じ画面からライブラリを更新するか、インストール先を元に戻すかを選べます。
- **GitHub から取り込み** — リポジトリやフォルダーの URL（`https://github.com/owner/repo`、`…/tree/branch/path`）を貼り付けると、
  `SKILL.md` を含むフォルダーをダウンロードして検証し、ライブラリに追加します。フォルダー・ZIP・`.skill` ファイル、単一の `.md` ファイル、ドラッグ＆ドロップにも対応。
  初回起動時は、すでにインストールされているスキルをライブラリへコピーします（原本はそのまま）。
  ライブラリのヘッダーでは取り込みボタンが **取り込み** グループにまとまっています: **フォルダー**、**Markdown**（ZIP・`.skill`・`.md`）、**JSON**（バックアップ）、**リンク・コード**（GitHub URL・共有コード・共有リンク）。
- **取り込み・インストール前のセキュリティゲートキーパー** — すべてのスキルを、アプリに内蔵した **[mcp-firewall](https://github.com/cheapbutsimilar/mcp-firewall) の Rust 移植版**
  （6 エンジン・65 ルール、ゼロ実行・オフライン、Node.js 不要）で静的スキャンし、**SAFE / CAUTION / BLOCK** と 0〜100 のリスクスコアで判定します。NVIDIA の `skillspector` CLI がインストールされていれば、**Deep Scan (SkillSpector)** で AI を使った 2 段階目のスキャンも別に確認できます。[セキュリティゲートキーパー](#セキュリティゲートキーパー) を参照してください。
- **更新前にパッチノート** — 新しいバージョンを確認すると、インストール前にリリースノートと **Update now** / **Later** を表示します。過去のリリースは **General › Patch Notes** で読めます。[パッチノートと更新の確認](#パッチノートと更新の確認) を参照してください。
- **複数選択と一括削除** — カードのチェックボックスを付けるか、グリッド上で選択ボックスをドラッグして（Shift で追加、Ctrl/⌘ で切り替え）複数のスキルを選び、確認ダイアログを経てまとめて削除します。[複数選択・ドラッグボックス・ゴミ箱](#複数選択ドラッグボックスゴミ箱) を参照してください。
- **ゴミ箱とワンクリック復元** — 削除したスキルは **ゴミ箱 (n)** タブへ移動し、そこからワンクリックで復元、または完全に削除できます。インストール済みのコピーとシンボリックリンクは既定で残ります。[複数選択・ドラッグボックス・ゴミ箱](#複数選択ドラッグボックスゴミ箱) を参照してください。
- **コードで共有** — ライブラリでカードを選んだまま **共有** を押すと、選んだスキルがあらかじめ選択されて一覧の先頭に並びます（何も選んでいなければライブラリ全体から始まります）。`AB3K9MZ` のような 7 文字のコードとリンクが発行されます。
  別のパソコンでは **取り込み** にコードかリンクを貼り付けるだけで、同じスキルがそのライブラリに入ります。検証と重複処理は ZIP 取り込みと同じです。
  バンドルは 2 MB まで、30 日後に自動で期限切れになります。
- **JSON バックアップ** — **エクスポート › JSON** は選んだスキル（または全部）を SHA-256 チェックサム付きの `.json` ファイル 1 つとしてローカルに保存します。既知の形式のトークンとホームフォルダーのパスは伏せられます。**取り込み › JSON** はファイルを検証し、すべてのスキルをスキャンしてから、重複を **スキップ / 上書き / 両方残す** から選ぶプレビューを表示します。
- **新しいスキル** — サイドバー下の **New skill +** で空のスキルを作ります。<kbd>Ctrl+N</kbd>（macOS では <kbd>⌘N</kbd>）はリンク・コードからのインポートを開きます。
- **編集** — フォーム（name・description・本文）または `SKILL.md` の原文で編集でき、スクリプトや参考資料も編集できます。
  ルール（64 文字の小文字・ハイフン名、1024 文字の説明、XML タグ禁止など）は入力中にリアルタイムで検査されます。
- **Claude アプリ** — claude.ai と Claude デスクトップにはスキルフォルダーがないため ZIP でアップロードします。ワンクリックで ZIP を作成し、
  ライブラリが変わると再アップロードを促します。
- **整理** — 同じ名前で内容が異なるスキルは残すバージョンを 1 つ選んで全体を揃え、旧 Codex の場所（`~/.codex/skills`）のスキルは
  現在の場所（`~/.agents/skills`）へ移動します。内容を混ぜることはなく、置き換えられた版はゴミ箱にバックアップされます。
- **安全** — 削除・上書きしたものはすべてゴミ箱フォルダーへ移動するので、元に戻せます。
- **どこからでも検索** — <kbd>Shift+Alt+F</kbd>（macOS では <kbd>⌥⇧F</kbd>）でウィンドウを開いてすぐ検索。トレイに常駐し、新しいスキルを通知します。
- **英語・韓国語 UI** — OS の言語に従い、**General › Language** で切り替えられます。

### 画面

**ライブラリ — 検索・タグ・お気に入りと、すべてのスキルの判定バッジ**

<p align="center"><img src="docs/screenshots/library.png" width="860" alt="ライブラリ" /></p>

**概要 — ライブラリとインストール先の状態、やることリスト**

<p align="center"><img src="docs/screenshots/overview.png" width="860" alt="概要" /></p>

**全エージェントにインストール — スキル 1 つ**

<p align="center"><img src="docs/screenshots/skill-install.png" width="860" alt="インストール" /></p>

**リンク・コードから取り込み**

<p align="center"><img src="docs/screenshots/github-import.png" width="860" alt="取り込み" /></p>

**7文字コードで共有**

<p align="center"><img src="docs/screenshots/share.png" width="860" alt="共有" /></p>

**インストール先**

<p align="center"><img src="docs/screenshots/targets.png" width="860" alt="インストール先" /></p>

**テーマ**

<p align="center"><img src="docs/screenshots/look.png" width="860" alt="テーマ" /></p>

## 検索・編集・ファイル

<p align="center"><img src="docs/assets/library-search-edit.gif" width="860" alt="ライブラリで検索して api-docs を開き、短い説明をフォームで書き直すと検査カードが問題なしに変わり、保存してからファイルタブで同梱スクリプトを開きます" /></p>

- **検索とフィルター** — 検索ボックスは入力に合わせて名前・説明・タグを探します。フィルタータブで *すべて*、*インストール済み*、*未インストール*、*やること*、*問題*、*ゴミ箱 (n)* を切り替え、タグチップでタグごとに絞れます。名前順・最近の変更順で並べ替え、お気に入りは常に上に表示されます。
- **フォームまたは原文で編集** — フォームで `name`、`description`、Markdown 本文を編集するか、**原文** に切り替えて frontmatter を含む `SKILL.md` 全体を編集します。
- **リアルタイム検査** — 入力中に **チェック** カードがルールを再確認します。名前は小文字・数字・ハイフン（64 文字まで）、description は何をして いつ使うかを書き（20 文字未満・1024 文字超は警告）、XML タグは使えず、本文は空にできません。保存はワンクリックで、自動同期がオンなら直接編集されていないインストール先のコピーにも反映されます。
- **ファイル** — スキルはフォルダーです。**ファイル** タブに `SKILL.md` と同梱のスクリプト・参考資料・テンプレートが並び、テキストファイルはエディターで開いたり、**新しいファイル** で追加したり、ゴミ箱へ送ったりできます。

**スキルの編集 — フォーム、リアルタイム検査、保存**

<p align="center"><img src="docs/screenshots/skill-edit.png" width="860" alt="編集" /></p>

**同梱ファイル — SKILL.md、スクリプト、参考資料**

<p align="center"><img src="docs/screenshots/skill-files.png" width="860" alt="ファイル" /></p>

## 差分比較と更新

<p align="center"><img src="docs/assets/compare-diff.gif" width="860" alt="概要にインストール先で変更されたスキルが表示され、比較を開くとライブラリの原本とインストール先の行単位の差分が表示されます。上書きでコピーを揃え、更新で別のエージェントのコピーも最新にします" /></p>

- **エージェントごとの状態を 1 画面に** — **概要** のやることリストに「インストール先の方が新しい」（または「ライブラリの方が新しい」）「更新あり」、エージェントにだけあるスキル（「ライブラリにない」）が、それぞれ解決する操作と一緒に並びます。
- **選ぶ前に比較** — **比較** を押すと、ライブラリの原本（赤い `−`）とインストール先（緑の `+`）をファイルごと・行ごとに表示します。片側にしかないファイルも表示されます。
- **どちらを残すか** — 同じ画面の **Update library**（インストール先 → ライブラリ）で編集されたコピーをライブラリへ取り込み、**Revert installed copy**（ライブラリ → インストール先）でコピーを原本に置き換えます。新しい側に揃えるボタンが強調され、より新しい・より長い内容を置き換えるときはもう一度確認します。どちらを選んでも押し出される内容はゴミ箱にバックアップされます。
- **更新あり** — ライブラリがインストール先より新しいときは **更新**（または概要の **更新 n 件をすべて適用**）が新しい版を配り、自動同期がオンなら自動で反映されます。

**差分比較 — ライブラリの原本とインストール先**

<p align="center"><img src="docs/screenshots/diff.png" width="860" alt="差分比較" /></p>

## 複数選択・ドラッグボックス・ゴミ箱

<p align="center"><img src="docs/assets/library-multi-trash.gif" width="860" alt="スキルカード 4 枚の上に紫の選択ボックスをドラッグし、「スキル 4 個をゴミ箱へ移動しますか？」の確認ダイアログを経てゴミ箱へ移し、ゴミ箱 (4) タブで 1 つを復元します" /></p>

- **ボックスで選ぶ、チェックで選ぶ** — ライブラリページの空きスペースならどこからでも（ヘッダー・ツールバーの余白・マージン・ガター）ドラッグすると、ボックスに触れたカードをすべて選択します。普通にクリックすればカードが開きます。Shift で追加、Ctrl/⌘ で切り替えで、これらのキーを押したままならカードの上からでも同じボックスが始まります。
- **お気に入りとカテゴリ** — カードにマウスを乗せて ☆ を押すか、右クリックでお気に入り・カテゴリ・選択・ゴミ箱へ移動を選びます。フィルタータブの下のバーでカテゴリを作り、カードをカテゴリへドラッグ、右クリックメニュー、選択バーの一括移動で分類します。カテゴリはタブ・検索・タグと組み合わせて絞り込めます。カテゴリを削除してもスキルは残り、未分類になります。JSON バックアップにカテゴリは含まれません。
  カードのチェックボックスでも選べ、Shift を押しながらクリックすると範囲選択になります。選択中はカードを普通にクリックしても開かず、選択が切り替わります。
- **選択バー** — ライブラリの下に **n 個選択 · すべて選択 · 選択解除 · 削除** が表示されます。
- **確認してから一括削除** — **削除** を押すと、スキル名が並んだ *「スキル n 個をゴミ箱へ移動しますか？」* の確認ダイアログが出ます。
  有効なアプリから、このツールがインストールした未変更のコピーも一緒に外すチェックボックスを選べます。消されるのではなくゴミ箱へ移動し、トーストでゴミ箱を知らせます。
- **ゴミ箱タブ** — **ゴミ箱 (n)** フィルターに削除したスキルと削除時刻が表示されます。**復元** でライブラリへワンクリックで戻り、**完全に削除**（または **ゴミ箱を空にする**）は原本とゴミ箱の記録を元に戻せない形で消します。
  同じ名前のスキルがすでにある場合は上書きせず、名前を変えてから復元するよう知らせます。
- **ラインエフェクト** — 選択したカードには紫の枠と柔らかいリング（`#7C6BFF`）が付き、選択中はチェックボックスが常に見えるので、何が移動するかを一目で確認できます。

**ドラッグボックスやチェックでカードを選択**

<p align="center"><img src="docs/screenshots/select-bar.png" width="860" alt="4 枚のスキルカードを選択し、選択バーが表示された状態" /></p>

**ゴミ箱 (n) — 復元／完全に削除**

<p align="center"><img src="docs/screenshots/trash.png" width="860" alt="復元と完全に削除があるゴミ箱タブのスキル一覧" /></p>

## ワンクリック同期 & スキル健康

<p align="center"><img src="docs/assets/one-click-sync.gif" width="860" alt="スキルを 1 つ開いて「7 か所にすべてインストール」を押すと、Claude Code、Codex、Gemini CLI、Grok Build、Antigravity、Cursor、Windsurf がすべて「最新」になり、続けてスキル健康レポートを確認します" /></p>

- **n か所にすべてインストール** — スキルの **インストール** タブが、未インストールまたは更新のある有効なインストール先を数え、ワンクリックですべてに入れます。
  各行が **未インストール** から **最新** に変わり、どのエージェントに入れたかをトーストで知らせます。
- **原本は 1 つ、エージェントは多数** — 同じスキルが Claude Code（`~/.claude/skills`）、Codex（`~/.agents/skills`）、Gemini CLI、Grok Build、Antigravity、Cursor、Windsurf に入り、その後の編集は自動同期ですべてのコピーに広がります。
- **次はコストを確認** — **スキル健康** 画面が、インストール済みスキルが毎セッション占めるコンテキスト固定コスト（推定）、Claude Code のログから読んだ実際の発動回数、死んだスキル、肥大化した description をまとめて表示します。価値のないスキルはアーカイブし、いつでも復元できます。詳しくは [スキル健康レポート](#スキル健康レポート-skill-health-report) へ。

**7 か所にすべてインストール — ワンクリック**

<p align="center"><img src="docs/screenshots/skill-install-all.png" width="860" alt="「7 か所にすべてインストール」後にすべてのインストール先が最新になったスキル画面" /></p>

**スキル健康レポート**

<p align="center"><img src="docs/screenshots/health.png" width="860" alt="コンテキスト固定コスト・発動回数・死んだスキル・description の圧縮提案を表示したスキル健康レポート" /></p>

## インストール先

| エージェント | ユーザー全体 | プロジェクト |
|---|---|---|
| Claude Code | `~/.claude/skills` | `<project>/.claude/skills` |
| Codex | `~/.agents/skills` | `<project>/.agents/skills` |
| Codex（旧） | `$CODEX_HOME/skills`（既定 `~/.codex/skills`）— フォルダーがあると初回起動時に有効 | |
| Gemini CLI | `~/.gemini/skills` — `~/.gemini` があると自動で有効 | `<project>/.gemini/skills` |
| Grok Build | `~/.grok/skills` — `~/.grok` があると自動で有効 | `<project>/.grok/skills` |
| Antigravity | `~/.gemini/antigravity/skills` — `~/.gemini/antigravity` があると自動で有効 | `<project>/.agent/skills` |
| Cursor | `~/.cursor/skills` — `~/.cursor` があると自動で有効 | `<project>/.cursor/skills` |
| Windsurf | `~/.codeium/windsurf/skills` — `~/.codeium/windsurf` があると自動で有効 | `<project>/.windsurf/skills` |
| Claude アプリ | ZIP アップロード（設定 › 機能 › スキル） | |

パスが異なる場合は **Locations › Change path** で合わせてください。**Add project** でプロジェクトフォルダーを選ぶと、選んだエージェントの上記のパスが追加されます。

## 同期状態

| 状態 | 意味 | できること |
|---|---|---|
| 最新 | ライブラリと同じ | 削除 |
| 更新あり | ライブラリの方が新しい | 更新（自動同期がオンなら自動） |
| インストール先の方が新しい · ライブラリの方が新しい · 内容が異なる | インストール先がライブラリと異なる（インストール先で編集された、双方が編集された、またはこのアプリが入れたものではない同名のスキル）。どちらが新しいかはファイルの更新日時で判断 | 比較 · Update library（インストール先 → ライブラリ） · Revert installed copy（ライブラリ → インストール先） — 置き換えられる側はゴミ箱へバックアップ |

## スキル健康レポート (Skill Health Report)

*このスキル、割に合っている？* **Skill health** 画面が、スキルごとに 2 つの数字で答えます。どちらもこのパソコンの中だけで計算します。

- **コンテキスト固定コスト（推定）** — エージェントは、インストールされた全スキルの `name` と `description` 全文を毎セッション先読みします。
  その大きさをトークン数で見積もります。実際のトークナイザーではなく、多めに見積もる単純な式です：
  スキルごとに `切り上げ(ASCII 文字 × 0.25 + その他の非 ASCII × 1 + CJK × 1.5 + 絵文字 × 2) + 4`。この式による数字にはすべて **推定 (est.)** と表示します。
  インストール済みスキルの合計、ライブラリ全体、インストール先ごとの値を表示します。
- **実際の発動回数** — Claude Code のローカルセッションログ（`~/.claude/projects/**/*.jsonl`）から、スキルごとの直近 30 日・90 日の発動回数と
  最後に使われた時刻を読み取ります。ログは読むだけで、変更も送信もしません。
  ログがない、または読めない場合は **未計測 (not measured)** と表示します — 0 回とは別です。
  現在読むのは Claude Code のログだけなので、他のエージェントにだけインストールされたスキルも *未計測* になります。
  Claude Code は古いログを削除するため、90 日の数字は残っている期間だけを反映します（何日分残っているかを画面に表示します）。
- **死んだスキル** — 有効なインストール先にインストールされていて、基準期間より古く、その期間に一度も発動していないスキルです（既定 30 日、60・90 日も選択可）。バッジのツールチップとスキル画面に、実際の値と基準を並べて表示します。
  概要の先頭に要約が出ます：セッションあたりのコンテキスト（推定）· 直近 30 日の発動回数 · 死んだスキルの数 · アーカイブで節約できるトークン。
- **ワンクリックでアーカイブ、いつでも復元** — アーカイブはスキルをライブラリフォルダー内の `_archive/<名前>/` へ **移動** するだけで、削除はしません。
  このアプリがインストールし、その後変更されていないコピーはゴミ箱へ移動し、インストール先で直接編集されたコピーには触れません（どこに残ったかを知らせます）。
  **復元** するとライブラリへ戻し、取り除いた場所へ再インストールします。ほかのものは上書きしません。
- **肥大化した description** — 基準（既定 1024 文字）を超える description には圧縮案を表示します：最初の文と「いつ使うか」の文だけを抜き出した下書きです。
  あくまで提案で、ファイルを自動で書き換えることはありません。

画面の表は、固定コスト・30 日／90 日の発動回数・最終発動・状態で並べ替えできます。
推定式、ログ形式、制限は [docs/SKILL-HEALTH.md](docs/SKILL-HEALTH.md)（韓国語）にあります。

## 開発

必要なもの：Rust（stable）、Node 22、Linux の場合は Tauri のシステムライブラリ
（`libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev`）。

```bash
npm install
```

```bash
npm run preview        # モックデータのブラウザープレビュー → http://127.0.0.1:5199
```

```bash
npm run dev            # 実際のアプリ
```

```bash
npm test               # cargo test --workspace
```

```bash
npm run lint           # clippy + UI チェック (JS 構文、インライン <style> 禁止、すべての t('…') に英語訳)
```

```bash
npm run screenshots    # docs/screenshots/*.png (英語)、docs/screenshots/ko/*.png (韓国語)
```

```bash
npm run demo           # docs/screenshots/demo.gif · demo-ko.gif (25fps、ffmpeg が必要、gifsicle でさらに小さく)
```

```bash
npm run build          # この OS のローカルインストーラー
```

```bash
npm run build:mac      # Mac でユニバーサル .app + .dmg を作成 (rustup target add aarch64-apple-darwin x86_64-apple-darwin)
```

UI の作業は Tauri なしでブラウザープレビュー上で行えます。`scripts/mock-api.js` がアプリと同じ形のモックブリッジを提供します。
プレビューの URL に `?lang=en|ko`、`?mode=light`、`?preset=forest`、`?empty=1`、`?welcome=1`、`?update=1`、`?importsec=caution|block` を付けると別の状態を確認できます。

### 翻訳

UI の文字列は `t('韓国語の原文')` で書き、英語は [`ui/shared/i18n-en.js`](ui/shared/i18n-en.js) に追加します。
Rust から送るメッセージは `tr!("한국어", "English")` で書きます。英語訳が欠けていると `npm run lint` が失敗します。

## プロジェクト構成

```
crates/core/        純粋なロジック + 単体テスト (SKILL.md の解析・検査、ライブラリ、インストール・同期、設定、ZIP、
                    GitHub からの取り込み、差分比較、スキル健康レポート、セキュリティスキャン (mcp-firewall 移植)、多言語メッセージ)
crates/devserver/   ブラウザープレビューサーバー
src-tauri/src/      アプリの骨組み：コマンド、トレイ、ウィンドウ、ホットキー、ワーカー、自動更新、GitHub ダウンロード、セキュリティゲート
ui/shared/          tokens.css, theme.js, i18n.js + i18n-en.js, util.js, icons.js, logos.js, bridge.js
ui/dashboard/       ダッシュボード (概要 · ライブラリ · スキル · インストール先 · スキル健康 · テーマ · 通知とショートカット · 一般)
scripts/            mock-api.js, preview.js, demo-gif.js, check-ui.js, make-icons.py, make-logos.js
docs/assets/        README デモ GIF (概要、セキュリティゲートキーパー、検索・編集、差分比較、複数選択・ゴミ箱、ワンクリック同期)
docs/screenshots/   README の静止画スクリーンショット (英語はルート、韓国語は ko/)
```

設定はアプリのデータフォルダー（Windows `%APPDATA%\com.cheapbutsimilar.skillslibrary\settings.json`、
macOS `~/Library/Application Support/com.cheapbutsimilar.skillslibrary/settings.json`）に、
インストール記録は同じフォルダーの `installs.json` にアトミックに保存されます。ライブラリの既定の場所もその下の `library` で、
**General › Library folder** から Git・クラウドドライブのフォルダーに変更できます。

詳しい構成やリリース手順は [英語版 README](README.md) と [docs/RELEASE.md](docs/RELEASE.md)、デザインの引き継ぎは [docs/HANDOFF.md](docs/HANDOFF.md) を参照してください。

## ライセンス

MIT

エージェントのロゴは [LobeHub Icons](https://github.com/lobehub/lobe-icons)（MIT）のものです。商標は Anthropic、OpenAI、Google、xAI、Anysphere、Cognition に帰属し、どのエージェントかを示す目的でのみ使用しています。

## 姉妹プロジェクト

**[Agent-Meter](https://github.com/cheapbutsimilar/Agent-Meter)** — AI コーディングエージェントの使用量と残量を表示するデスクトップウィジェットです。

## クレジット

**制作ツール** — `Pickle` · `OpenAI Codex`

**セキュリティエンジンと参考**

- [`mcp-firewall`](https://github.com/cheapbutsimilar/mcp-firewall) — 内蔵 Rust セキュリティルール 65 個のうち 62 個の移植元です（ネイティブのスキャンエンジンとして組み込んでいます）。
- [NVIDIA SkillSpector](https://github.com/NVIDIA/SkillSpector)（Apache 2.0）— 任意の Deep Scan CLI 連携と、追加セキュリティルールの参考にしています。
