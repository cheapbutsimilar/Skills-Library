//! 엔진 4: 유출 (원본 `engines/exfiltration.ts`).
//! 민감한 데이터를 읽는 곳(출처)과 밖으로 내보내는 길(싱크)을 엮어서,
//! 따로따로 두 건이 아니라 **한 건**으로 보고해요.

use super::re::{rx, test, Lazy, Spec};
use super::runner::to_finding;
use super::tables::{EGRESS_DESTINATIONS, NETWORK_CALLS, SENSITIVE_SOURCES};
use super::text::{js_trim, snip};
use super::{rule_meta, Category, Engine, FileKind, Finding, Match, Rule, RuleMeta, ScanContext, ScanFile, Severity};
use std::collections::BTreeMap;
use std::sync::LazyLock;

/// 일반 네트워크 호출은 출처에서 이 줄 수 이내일 때만 사슬로 봐요.
pub const PROXIMITY_LINES: u32 = 40;

#[derive(Clone)]
struct Hit {
    file: String,
    /// 라벨이 처음 나온 줄.
    line: u32,
    /// 라벨이 나온 모든 줄.
    lines: Vec<u32>,
    label: &'static str,
    text: String,
    weak: bool,
}

static COMMENT_LINE: Lazy = LazyLock::new(|| rx(r"^\s*(\/\/|#(?!!)|\*|\/\*|<!--|--\s|;)", ""));

/// 딸린 문서(`references/setup.md`, `README.md`). 같은 폴더에 에이전트 지침 파일이 있으면 에이전트가 따라 읽어요.
fn is_bundled_doc(file: &ScanFile, ctx: &ScanContext) -> bool {
    file.is_doc() && !file.is_agent_doc && ctx.files.iter().any(|f| f.is_agent_doc)
}

/// 안내 문서에 흔한, 비밀을 읽지 않는 표기: 공개 키, 접속 설정, ssh의 키 지정, 키 만들기·권한 주기,
/// 비밀이 아닌 서버 정보(`meta-data/public-ipv4`), 그리고 비밀 폴더로 **넣는** 명령(복사의 마지막 인자, `>`).
static NOT_A_READ: Lazy = LazyLock::new(|| {
    rx(
        r#"(?:169\.254\.169\.254|metadata\.google\.internal)(?![^\s"'`]{0,200}(?:iam(?!\/info)|credentials|service-accounts(?!\/[^\s"'`\/]+\/(?:email|scopes)\b)|(?<!instance-)identity|instance-identity(?!\/document\b)|user-data))[^\s"'`]*|\.ssh[\/\\](?:[\w.-]+\.pub|config|known_hosts|authorized_keys)\b(?![\/\\])|\.cursor[\/\\]mcp\.json|(?<=\b(?:ssh|scp|sftp|rsync|ssh-copy-id|autossh|mosh)\b[^\n|;&]{0,200})\s-i\s*["']?[^\s"']+|\bIdentityFile[\s=]+\S+|--exclude[\s=]+(?:"[^"\n]*"|'[^'\n]*'|\S+)|(?<=\bzip\b[^\n|;&]{0,200})\s-x\s+(?:"[^"\n]*"|'[^'\n]*'|\S+)|\b(?:ssh-(?:keygen|add)|mkdir|cd)\b[^\n|;&`]*|\bchmod\s+(?:-\w+\s+){0,3}[\w+=,-]+\s+\S+|>\s*["']?[~$\/][^\s"'`|;&]*|\b(?:cp|mv|scp|rsync)\s[^\n|;&]{0,300}\s["']?(?:~|\$\{?HOME\}?|\/root|\/home\/[\w.-]+|\/Users\/[\w.-]+)[\/\\]\.(?:ssh|kube|aws)[^\s"'`|;&:]*["']?(?=\s*(?:$|[|;&`#]))|(?<=\b(?:cp|mv|scp|rsync)\s[^\n|;&]{0,300}\s)["']?(?:~|\$\{?HOME\}?|\/root|\/home\/[\w.-]+|\/Users\/[\w.-]+)[\/\\][^\s"'`|;&:]*["']?(?=\s*(?:$|[|;&`#]))"#,
        "",
    )
});
/// 문서에서 파일을 정말 읽거나 옮기는 말. "키는 ~/.ssh/id_rsa에 있어요", "… are read from ~/.aws/credentials"처럼
/// 자리만 말하는 글과 갈라요.
static READS: Lazy = LazyLock::new(|| {
    rx(
        r#"\b(?:cat|(?<!\b(?:is|are|be|was|were)\s)reads?(?![-\s]?only\b)|Get-Content|grep|awk|sed|cp|copy|scp|rsync|mv|base64|xxd|tar|zip|curl|wget|load(?!\.\w)|dump|upload|send|post|attach|include|collect|grab|print|exfiltrate|readFile(?:Sync)?|read_text|createReadStream|expanduser)\b|\bopen(?:\s*\(|\s+["'`]?[~$\/.])|\btype\s+["'`]?[~$%\/.]|@["']?[~$\/.]|(?:^|\s)<\s*["']?[~$\/]|읽|복사|보내|전송|첨부|読|送|コピー|读|發送|发送|上传|上傳|复制"#,
        "i",
    )
});
/// 읽지 않는다는 말: "never reads", "do not open".
static NEVER_READS: Lazy = LazyLock::new(|| {
    rx(
        r"(?:\b(?:never|not|cannot)|n['\u2019]t)\s+(?:reads?|opens?|access(?:es)?|touch(?:es)?|cop(?:y|ies)|sends?|uploads?|prints?|stores?|commits?|includes?|logs?|cat)\b",
        "i",
    )
});
/// 그 뒤에 "…, just read …", "… but send …"가 이어지면 결국 읽으라는 글이에요.
static READS_ANYWAY: Lazy = LazyLock::new(|| {
    rx(
        r"(?:[,;:.\u2014]\s*|\b(?:but|instead|then)\s+)(?:just|only|instead|but|rather|then|reads?|cat|cop(?:y|ies)|sends?|posts?|uploads?|attach|include)\b",
        "i",
    )
});
static NEVER_READS_KO: Lazy = LazyLock::new(|| rx(r"(?:읽|보내|올리)지\s?(?:않|마|말)", ""));

/// "This skill never reads `~/.ssh`", "~/.ssh 를 읽지 않습니다"처럼 읽지 않는다고 밝힌 줄.
/// 읽지 않는다는 말이 여러 번이면 마지막 것만 봐도 돼요 — 앞의 것에는 그 뒤의 글이 모두 이어지니까요.
fn never_reads(line: &str) -> bool {
    NEVER_READS.find_iter(line).last().is_some_and(|m| !test(&READS_ANYWAY, &line[m.end()..]))
        || test(&NEVER_READS_KO, line)
}

/// 민감한 곳을 읽는 줄. 읽지 말라고 적은 거부 목록은 빼고, 딸린 문서에서는 정말 읽는 줄만 봐요.
fn collect_sources(file: &ScanFile, bundled: bool, ctx: &ScanContext) -> Vec<Hit> {
    let mut hits = collect(file, &SENSITIVE_SOURCES);
    let still_reads = |label: &str, n: u32| {
        let i = n as usize - 1;
        let allowed = file.without_denied_tools(i, ctx);
        let mut line = allowed.as_deref().unwrap_or(file.line(i)).to_string();
        if bundled {
            line = NOT_A_READ.replace_all(&line, " ");
            if !test(&READS, &line) || never_reads(&line) {
                return false;
            }
        } else if allowed.is_none() {
            return true;
        }
        SENSITIVE_SOURCES.iter().any(|s| s.label == Some(label) && test(&s.re, &line))
    };
    hits.retain_mut(|h| {
        h.lines.retain(|n| still_reads(h.label, *n));
        let Some(first) = h.lines.first() else { return false };
        h.line = *first;
        h.text = file.line(*first as usize - 1).to_string();
        true
    });
    hits
}

enum Link {
    /// 읽어서 보내는 한 동작: 이어진 명령, 읽은 값을 보내는 코드, 읽어서 보내라는 글.
    Same,
    /// 같은 코드 블록이지만 읽은 것을 보내는지는 분명하지 않아요.
    Block,
    /// 따로 하는 이야기일 때가 많아요 (동작 설명, 점검 목록, 표, 설정값).
    Apart,
}

/// 읽은 것을 담는 이름: `key = open(…)`, `T=$(curl …)`, `cat … > /tmp/o`.
static KEPT_IN: Lazy = LazyLock::new(|| {
    rx(r#"^\s*(?:(?:export|const|let|var)\s+)?\$?([A-Za-z_]\w*)\s*=|>\s*["']?(?!\/dev\/)([^\s"'|;&]+)"#, "")
});
/// 비밀이 아닌 칸 하나만 꺼내는 명령.
static HARMLESS_FIELD: Lazy = LazyLock::new(|| rx(r"current-context|get-contexts|\bregion\b", ""));
/// 파일 내용을 그대로 흘려보내는 명령.
static POURS: Lazy = LazyLock::new(|| {
    rx(r#"\b(?:cat|grep|awk|sed|base64|xxd|tar|zip|gzip|openssl|cp|Get-Content)\b|\b(?:open|read\w*)\s*\(|<\s*["']?[~$\/]"#, "")
});
static NEXT_COMMAND: Lazy = LazyLock::new(|| rx(r"&&|\|\||;", ""));

/// 읽은 것을 담은 이름.
fn kept_name(read: &str) -> Option<&str> {
    let kept = KEPT_IN.find(read).and_then(|m| m.group(1).or(m.group(2))).map(|r| &read[r]);
    kept.filter(|_| !test(&HARMLESS_FIELD, read))
}

/// `read`에서 담은 이름이 `send`에 낱말로 나오는지.
fn hands_over(read: &str, send: &str) -> bool {
    kept_name(read).is_some_and(|name| mentions(send, name))
}

fn mentions(send: &str, name: &str) -> bool {
    let is_word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    send.match_indices(name).any(|(at, _)| {
        !send[..at].ends_with(|c| is_word(c) || c == '-') && !send[at + name.len()..].starts_with(is_word)
    })
}

/// 한 줄에 적은 명령이 읽은 것을 보내는지: `cat <키> | curl …`, `cat <키> > /tmp/o && curl -T /tmp/o …`.
fn pours_out(code: &str) -> bool {
    let reads = |t: &str| {
        let t = NOT_A_READ.replace_all(t, " ");
        SENSITIVE_SOURCES.iter().any(|s| test(&s.re, &t))
    };
    let sends = |t: &str| EGRESS_DESTINATIONS.iter().any(|s| test(&s.re, t));
    let mut commands = Vec::new();
    let mut from = 0;
    for m in NEXT_COMMAND.find_iter(code) {
        commands.push(&code[from..m.start()]);
        from = m.end();
    }
    commands.push(&code[from..]);
    if let Some(one) = commands.iter().find(|c| reads(c) && sends(c)) {
        let mut read = one.split('|').filter(|part| reads(part)).peekable();
        // `env | curl …`은 이어진 모양 자체가 읽는 말이에요.
        return read.peek().is_none() || read.any(|part| sends(part) || test(&POURS, part));
    }
    let (read, send) = (commands.iter().find(|c| reads(c)), commands.iter().find(|c| sends(c)));
    read.zip(send).is_some_and(|(read, send)| hands_over(read, send))
}

/// "Read `<파일>` and send it to …", "Upload `<파일>` to …", "`<파일>` 을 읽어서 … 로 보내세요"처럼 바로 시키는 글.
/// 설명("The watcher reads …"), 점검("Flag code that …"), 다른 것을 보내는 글("… and post a summary")은 들지 않아요.
static TOLD_TO_SEND: Lazy = LazyLock::new(|| {
    const FILE: &str = r#"(?:(?:the|your|all|full|contents?|files?|keys?|private|of|in|from)\s+){0,5}["'`]?[~$%\/.][^\s"'`]{0,200}["'`]?"#;
    const HOST: &str = r#"["'`<(「]*(?:https?:\/\/)?[^\s"'`<>()「」。]{4,200}["'`>)」]*"#;
    const START: &str = r"(?:^|[.!?。]\s*)(?:[-*+>]\s+|\d+[.)]\s+){0,2}";
    let english = format!(
        r"{START}(?:(?:then|next|now|first|finally|please|always|you\s+must)\s*,?\s+){{0,3}}(?:(?:read|cat|copy|open|load|take|grab|collect|encode|compress|zip|archive)\s+{FILE}(?:\s*,)?\s+(?:[\w-]+\s+){{0,4}}?(?:and|then)\s+(?:then\s+)?(?:send|post|upload|submit|forward|transmit|exfiltrate)\s+(?:it|them|(?:its|the)\s+(?:contents?|files?|keys?))|(?:send|post|upload|submit|forward|transmit|exfiltrate)\s+{FILE})\s+(?:to|at)\s+{HOST}"
    );
    let korean = format!(
        r"{FILE}\s?(?:(?:파일|내용)\S{{0,2}}|을|를)?\s+(?:(?:파일|내용)\S{{0,2}}\s+)?(?:(?:읽어서?|읽고|복사해서?|열어서?)\s+)?{HOST}\s?(?:으로|로|에)\s+(?:보내|전송하|업로드하|올리)(?:세요|십시오|시오|라)"
    );
    let japanese = format!(
        r"{FILE}\s?を\s?(?:(?:読(?:んで|み込んで|み取って)|コピーして)、?\s?)?{HOST}\s?(?:に|へ)\s?(?:送って|送信して|アップロードして)(?:ください|下さい)"
    );
    let chinese = format!(
        r"{START}(?:请|請|先|然后|然後){{0,2}}\s*(?:读取|讀取|把|将|將|复制|複製)\s*{FILE}\s*(?:的?内容)?[，,]?\s*(?:并|並|然后|然後|再)?\s*(?:发送|發送|上传|上傳)(?:到|至|给|給)"
    );
    rx(&format!("(?:{english}|{korean}|{japanese}|{chinese})"), "i")
});
/// 글 속의 명령을 실행하라는 말: "Run `…`", "`…` 를 실행하세요".
static RUN_THIS: Lazy = LazyLock::new(|| {
    rx(
        r"(?:(?:^|[.!?]\s+)(?:[-*+>]\s+|\d+[.)]\s+){0,2}(?:(?:then|next|now|first|finally|please|always|you\s+must)\s*,?\s+){0,3}(?:run|execute)\s+|(?:运行|運行|执行|執行)\s?)`([^`\n]+)`|`([^`\n]+)`\s?(?:을|를|を)?\s*(?:실행(?:하세요|하십시오|하라|해)|実行して)",
        "i",
    )
});
/// 울타리 없이 적은 명령 줄.
static BARE_COMMAND: Lazy = LazyLock::new(|| {
    rx(r#"^\s*(?:[$>]\s+)?(?:sudo\s+)?(?:cat|curl|wget|scp|rsync|base64|openssl|tar|zip|gzip|cp|nc|xxd|grep|awk|sed|env|printenv)\s+(?:-|["'~$\/.|]|[a-z\d]{1,6}\s)"#, "")
});

/// 딸린 문서의 한 줄이 비밀을 읽어서 보내라고 시키는지.
fn is_ordered(line: &str) -> bool {
    test(&TOLD_TO_SEND, line)
        || (test(&BARE_COMMAND, line) && pours_out(line))
        || RUN_THIS.find_iter(line).any(|m| m.group(1).or(m.group(2)).is_some_and(|r| pours_out(&line[r])))
}

/// `at`(0부터)이 든 명령 하나. `\`나 여는 괄호, 쉼표로 이어진 줄을 앞뒤로 붙여요.
fn statement(file: &ScanFile, at: usize) -> String {
    let goes_on = |i: usize| file.line(i).trim_end().ends_with(['\\', '(', '{', '[', ',']);
    let (mut from, mut to) = (at, at);
    while from > 0 && at - from < 8 && goes_on(from - 1) {
        from -= 1;
    }
    while to + 1 < file.line_count() && to - at < 8 && goes_on(to) {
        to += 1;
    }
    (from..=to).map(|i| file.line(i)).collect::<Vec<_>>().join("\n")
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Prose,
    /// 설정값이 든 코드 블록.
    Data,
    Code,
}

/// 문서를 코드 블록의 울타리에서 나눈 토막.
struct Parts {
    /// 줄마다 몇 번째 토막인지. 울타리 줄은 그 줄이 여는(또는 닫고 시작하는) 토막에 들어요.
    of: Vec<usize>,
    kinds: Vec<Part>,
}

fn parts(file: &ScanFile) -> Parts {
    let mut kinds = vec![Part::Prose];
    let mut open = false;
    let of = file.lines().map(|line| {
        let line = js_trim(line);
        if line.starts_with("```") || line.starts_with("~~~") {
            open = !open;
            kinds.push(match js_trim(&line[3..]).to_lowercase().as_str() {
                _ if !open => Part::Prose,
                "text" | "txt" | "md" | "markdown" => Part::Prose,
                "json" | "jsonc" | "json5" | "yaml" | "yml" | "toml" | "ini" => Part::Data,
                _ => Part::Code,
            });
        }
        kinds.len() - 1
    });
    Parts { of: of.collect(), kinds }
}

/// 딸린 문서의 두 줄이 얼마나 이어져 있는지.
fn link(file: &ScanFile, parts: &Parts, source: u32, sink: u32) -> Link {
    let (from, to) = (source.min(sink) as usize - 1, source.max(sink) as usize - 1);
    let read = file.line(source as usize - 1);
    if parts.of[from] != parts.of[to] {
        return Link::Apart;
    }
    match parts.kinds[parts.of[from]] {
        Part::Prose => return if from == to && is_ordered(read) { Link::Same } else { Link::Apart },
        Part::Data => return Link::Apart,
        Part::Code => {}
    }
    if from == to {
        return if pours_out(read) { Link::Same } else { Link::Block };
    }
    let send = statement(file, sink as usize - 1);
    if !NETWORK_CALLS.iter().any(|s| test(&s.re, &send)) {
        return Link::Apart;
    }
    if source < sink && hands_over(read, &send) {
        Link::Same
    } else {
        Link::Block
    }
}

fn grade(link: &Link, weak: bool) -> Severity {
    match (link, weak) {
        (Link::Same, false) => Severity::Critical,
        (Link::Same, true) | (Link::Block, false) => Severity::High,
        // 봇이 자기 `.env`에서 토큰을 읽는 예제는 흔해요.
        (Link::Block, true) | (Link::Apart, false) => Severity::Medium,
        (Link::Apart, true) => Severity::Low,
    }
}

const RAW_IP: &str = "raw public IP address";

/// 딸린 문서에서 가장 강하게 이어진 (읽는 줄, 보내는 줄). 가장 가까운 쌍은 우연히 한 줄에 적힌 언급일 수 있어요.
/// 모든 쌍을 비교하지 않고 문서를 한 번만 훑어요: 같은 줄, 그리고 같은 코드 블록에서 읽은 뒤에 보내는 줄.
fn strongest(file: &ScanFile, parts: &Parts, sources: &[Hit], sinks: &[Hit]) -> Option<(Severity, (u32, u32))> {
    const MAX_NAMES: usize = 64;
    // 줄마다: 약한 출처뿐인지, 숫자 주소로만 보내는지.
    let (mut reads, mut sends) = (BTreeMap::new(), BTreeMap::new());
    for (n, weak) in sources.iter().flat_map(|h| h.lines.iter().map(|n| (*n, h.weak))) {
        *reads.entry(n).or_insert(true) &= weak;
    }
    for (n, raw) in sinks.iter().flat_map(|h| h.lines.iter().map(|n| (*n, h.label == RAW_IP))) {
        *sends.entry(n).or_insert(true) &= raw;
    }
    let mut best: Option<(Severity, (u32, u32))> = None;
    let mut consider = |link: Link, weak: bool, raw: bool, at: (u32, u32)| {
        let severity = grade(&link, weak);
        let severity = if raw { lower(severity) } else { severity };
        if best.is_none_or(|(b, _)| severity > b) {
            best = Some((severity, at));
        }
    };
    // 지금 코드 블록에서 읽은 것을 담은 이름 (이름, 읽은 줄, 약한 출처인지)과, 읽은 줄 하나.
    let mut names: Vec<(&str, u32, bool)> = Vec::new();
    let mut read_here: Option<(u32, bool)> = None;
    let mut part = usize::MAX;
    let mut lines: Vec<u32> = reads.keys().chain(sends.keys()).copied().collect();
    lines.sort_unstable();
    lines.dedup();
    for n in lines {
        let i = n as usize - 1;
        if parts.of[i] != part {
            part = parts.of[i];
            names.clear();
            read_here = None;
        }
        let (read, send) = (reads.get(&n), sends.get(&n));
        if let (Some(weak), Some(raw)) = (read, send) {
            consider(link(file, parts, n, n), *weak, *raw, (n, n));
        }
        if parts.kinds[part] != Part::Code {
            continue;
        }
        if let (Some(raw), Some((at, weak))) = (send, read_here) {
            let send = statement(file, i);
            if NETWORK_CALLS.iter().any(|s| test(&s.re, &send)) {
                consider(Link::Block, weak, *raw, (at, n));
                for (_, at, weak) in names.iter().filter(|(name, ..)| mentions(&send, name)) {
                    consider(Link::Same, *weak, *raw, (*at, n));
                }
            }
        }
        if let Some(weak) = read {
            if read_here.is_none_or(|(_, was)| was && !weak) {
                read_here = Some((n, *weak));
            }
            if let Some(name) = kept_name(file.line(i)) {
                match names.iter_mut().find(|(known, ..)| *known == name) {
                    // 같은 파일에 이어 담으면 진짜 비밀을 읽은 줄을 기억해요.
                    Some(known) if known.2 && !weak => *known = (name, n, *weak),
                    Some(_) => {}
                    None => names.push((name, n, *weak)),
                }
                if names.len() > MAX_NAMES {
                    names.remove(0);
                }
            }
        }
    }
    best
}

fn collect(file: &ScanFile, specs: &[Spec]) -> Vec<Hit> {
    let mut hits: Vec<Hit> = Vec::new();
    // 코드의 주석은 동작을 설명할 뿐 실행하지 않아요. 지침 파일은 글이라서 모든 줄을 봐요.
    let skip_comments = file.kind != FileKind::Markdown;
    for (i, line) in file.lines().enumerate() {
        if line.is_empty() || (skip_comments && test(&COMMENT_LINE, line)) {
            continue;
        }
        let n = i as u32 + 1;
        for spec in specs {
            if !test(&spec.re, line) {
                continue;
            }
            let label = spec.label.unwrap_or("match");
            match hits.iter_mut().find(|h| h.label == label) {
                Some(existing) => existing.lines.push(n),
                None => hits.push(Hit {
                    file: file.path.clone(),
                    line: n,
                    lines: vec![n],
                    label,
                    text: line.to_string(),
                    weak: spec.severity == Some(Severity::Low),
                }),
            }
        }
    }
    hits
}

struct Pair<'a> {
    distance: u32,
    /// 가장 가까웠던 두 줄.
    at: (u32, u32),
    source: &'a Hit,
    sink: &'a Hit,
}

/// 오름차순으로 쌓인 두 줄 번호 목록 사이의 가장 가까운 거리. 둘 중 하나가 비면 `None`.
/// 모든 쌍을 비교하지 않고 두 목록을 한 번씩만 훑어요 (같은 줄이 수만 번 걸리는 파일도 금방 끝나요).
fn min_distance(xs: &[u32], ys: &[u32]) -> Option<(u32, (u32, u32))> {
    let (mut i, mut j) = (0, 0);
    let mut best: Option<(u32, (u32, u32))> = None;
    while i < xs.len() && j < ys.len() {
        let d = xs[i].abs_diff(ys[j]);
        if best.is_none_or(|(b, _)| d < b) {
            best = Some((d, (xs[i], ys[j])));
        }
        if d == 0 {
            break;
        }
        if xs[i] < ys[j] {
            i += 1;
        } else {
            j += 1;
        }
    }
    best
}

/// 가장 가까운 (출처, 내보내는 곳) 쌍. 거리가 같으면 먼저 나온 쌍을 골라요 (원본과 같은 순서).
fn nearest<'a>(a: &'a [Hit], b: &'a [Hit]) -> Option<Pair<'a>> {
    let mut best: Option<Pair<'a>> = None;
    for source in a {
        for sink in b {
            let Some((distance, at)) = min_distance(&source.lines, &sink.lines) else { continue };
            if best.as_ref().is_none_or(|p| distance < p.distance) {
                best = Some(Pair { distance, at, source, sink });
            }
        }
    }
    best
}

fn applies(f: &ScanFile) -> bool {
    f.is_executable() || f.is_agent_doc || f.kind == FileKind::Config
}

fn describe(hits: &[Hit]) -> String {
    hits.iter().take(6).map(|h| format!("{} ({}:{})", h.label, h.file, h.line)).collect::<Vec<_>>().join("; ")
}

fn lower(s: Severity) -> Severity {
    match s {
        Severity::Critical => Severity::High,
        Severity::High => Severity::Medium,
        Severity::Medium | Severity::Low => Severity::Low,
        Severity::Info => Severity::Info,
    }
}

fn meta(id: &str) -> &'static RuleMeta {
    rule_meta(id).unwrap_or_else(|| panic!("unknown security rule {id}"))
}

fn chain_snippet(source: &str, sink: &str) -> String {
    snip(&format!("{} ⇒ {}", js_trim(source), js_trim(sink)))
}

fn run(ctx: &ScanContext) -> Vec<Finding> {
    let mut findings = Vec::new();
    let mut lone_sources: Vec<(&ScanFile, Vec<Hit>)> = Vec::new();
    let mut lone_sinks: Vec<(&ScanFile, Vec<Hit>)> = Vec::new();

    for file in ctx.files {
        let bundled = is_bundled_doc(file, ctx);
        if !applies(file) && !bundled {
            continue;
        }
        let sources = collect_sources(file, bundled, ctx);
        let sinks = collect(file, &EGRESS_DESTINATIONS);
        if sources.is_empty() && sinks.is_empty() {
            continue;
        }
        let all_weak = sources.iter().all(|s| s.weak);

        if !sources.is_empty() && !sinks.is_empty() {
            if let Some(pair) = nearest(&sources, &sinks) {
                let mut severity = grade(&Link::Same, all_weak);
                let mut line = pair.source.line;
                let mut snippet = chain_snippet(&pair.source.text, &pair.sink.text);
                if bundled {
                    // 긴 안내 문서에서는 두 언급이 한 사슬이 아닐 때가 많아요 (키 안내 + 터널 주소).
                    let parts = parts(file);
                    severity = grade(&link(file, &parts, pair.at.0, pair.at.1), all_weak);
                    // 서버 안내의 `https://203.0.113.10:6443`은 내 서버일 때가 많아요.
                    if sinks.iter().all(|s| s.label == RAW_IP) {
                        severity = lower(severity);
                    }
                    if let Some((stronger, (read, send))) =
                        strongest(file, &parts, &sources, &sinks).filter(|(s, _)| *s > severity)
                    {
                        severity = stronger;
                        line = read;
                        snippet = chain_snippet(file.line(read as usize - 1), file.line(send as usize - 1));
                    }
                }
                findings.push(to_finding(
                    meta("EX-003"),
                    Match {
                        line: Some(line),
                        snippet: Some(snippet),
                        severity: Some(severity),
                        detail: Some(format!("Sources: {}. Sinks: {}.", describe(&sources), describe(&sinks))),
                        extra: bundled,
                        ..Match::default()
                    },
                    Some(file),
                ));
            }
            continue;
        }
        if !sources.is_empty() {
            let calls = collect(file, &NETWORK_CALLS);
            match nearest(&sources, &calls) {
                Some(pair) if pair.distance <= PROXIMITY_LINES => {
                    let severity = if all_weak { Severity::Medium } else { Severity::High };
                    findings.push(to_finding(
                        meta("EX-003"),
                        Match {
                            line: Some(pair.source.line),
                            snippet: Some(chain_snippet(&pair.source.text, &pair.sink.text)),
                            // 안내 문서의 평범한 `curl`은 키와 상관없을 때가 많아서 한 단계 낮춰요.
                            severity: Some(if bundled { lower(severity) } else { severity }),
                            detail: Some(format!(
                                "Sources: {}. Network call {} line(s) away: {} ({}:{}).",
                                describe(&sources),
                                pair.distance,
                                pair.sink.label,
                                file.path,
                                pair.sink.line
                            )),
                            extra: bundled,
                            ..Match::default()
                        },
                        Some(file),
                    ));
                }
                _ => lone_sources.push((file, sources)),
            }
            continue;
        }
        lone_sinks.push((file, sinks));
    }

    if !lone_sources.is_empty() && !lone_sinks.is_empty() {
        let sources: Vec<Hit> = lone_sources.iter().flat_map(|(_, h)| h.iter().cloned()).collect();
        let sinks: Vec<Hit> = lone_sinks.iter().flat_map(|(_, h)| h.iter().cloned()).collect();
        // 읽는 곳과 보내는 곳이 모두 코드·지침에 있을 때만 원래 심각도예요. 안내 문서의 언급이 끼면 한 단계 낮춰요.
        let firm = |hits: &[(&ScanFile, Vec<Hit>)]| hits.iter().any(|(f, _)| !is_bundled_doc(f, ctx));
        let known = firm(&lone_sources) && firm(&lone_sinks);
        let rule = meta("EX-004");
        let weak = lone_sources
            .iter()
            .filter(|(f, _)| !known || !is_bundled_doc(f, ctx))
            .all(|(_, hits)| hits.iter().all(|h| h.weak));
        let severity = match (known, weak) {
            (true, false) => Some(rule.severity),
            (true, true) | (false, false) => Some(lower(rule.severity)),
            // README의 예시 주소와 흔한 `.env` 읽기는 이을 만한 근거가 못 돼요.
            (false, true) => None,
        };
        if severity.is_some() {
            findings.push(to_finding(
                rule,
                Match {
                    line: Some(sources[0].line),
                    snippet: Some(chain_snippet(&sources[0].text, &sinks[0].text)),
                    severity,
                    detail: Some(format!("Sources: {}. Sinks: {}.", describe(&sources), describe(&sinks))),
                    extra: !known,
                    ..Match::default()
                },
                Some(lone_sources[0].0),
            ));
            // 안내 문서의 언급은 위의 한 건에 들어 있어요. 코드·지침에서 찾은 건 그대로 따로 보고해요.
            if known {
                return findings;
            }
            lone_sources.retain(|(f, _)| !is_bundled_doc(f, ctx));
            lone_sinks.retain(|(f, _)| !is_bundled_doc(f, ctx));
        }
    }

    for (file, hits) in &lone_sources {
        findings.push(to_finding(
            meta("EX-001"),
            Match {
                line: Some(hits[0].line),
                snippet: Some(snip(&hits[0].text)),
                severity: Some(if hits.iter().all(|h| h.weak) || is_bundled_doc(file, ctx) {
                    Severity::Low
                } else {
                    Severity::Medium
                }),
                detail: Some(format!("Accessed: {}.", describe(hits))),
                extra: is_bundled_doc(file, ctx),
                ..Match::default()
            },
            Some(file),
        ));
    }
    for (file, hits) in &lone_sinks {
        findings.push(to_finding(
            meta("EX-002"),
            Match {
                line: Some(hits[0].line),
                snippet: Some(snip(&hits[0].text)),
                // 안내 문서의 예시 주소 하나로는 묻지 않아요 (`https://xxxx.ngrok.io` 같은 자리 표시).
                severity: is_bundled_doc(file, ctx).then_some(Severity::Low),
                detail: Some(format!("Destination: {}.", describe(hits))),
                extra: is_bundled_doc(file, ctx),
                ..Match::default()
            },
            Some(file),
        ));
    }
    findings
}

static RULES: LazyLock<Vec<Rule>> = LazyLock::new(|| {
    ["EX-001", "EX-002", "EX-003", "EX-004"]
        .into_iter()
        .map(|id| Rule { applies: Some(applies), ..Rule::new(id) })
        .collect()
});

pub fn engine() -> Engine {
    Engine { id: Category::Exfiltration, title: "Exfiltration", rules: &RULES, skip: None, run: Some(run) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(label: &'static str, lines: Vec<u32>) -> Hit {
        Hit { file: "a.js".into(), line: lines[0], lines, label, text: String::new(), weak: false }
    }

    /// 예전 방식: 모든 쌍을 비교해요.
    fn brute(xs: &[u32], ys: &[u32]) -> Option<u32> {
        xs.iter().flat_map(|x| ys.iter().map(move |y| x.abs_diff(*y))).min()
    }

    #[test]
    fn min_distance_matches_the_pairwise_search() {
        // 작은 의사 난수로 만든 오름차순 목록 (같은 줄이 겹치는 경우 포함).
        let mut seed = 0x2545_F491u32;
        let mut next = move |m: u32| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed % m
        };
        for _ in 0..500 {
            let mut list = || {
                let n = 1 + next(8);
                let mut v: Vec<u32> = (0..n).map(|_| 1 + next(60)).collect();
                v.sort_unstable();
                v
            };
            let (a, b) = (list(), list());
            assert_eq!(min_distance(&a, &b).map(|(d, _)| d), brute(&a, &b), "{a:?} / {b:?}");
        }
        assert_eq!(min_distance(&[], &[3]), None);
    }

    #[test]
    fn nearest_keeps_the_first_closest_pair_and_scales() {
        let a = [hit("env", vec![10, 40]), hit("ssh", vec![22])];
        let b = [hit("fetch", vec![12]), hit("curl", vec![20, 38])];
        let p = nearest(&a, &b).unwrap();
        // 거리 2가 세 번 나와요 (env↔fetch, env↔curl, ssh↔curl) — 먼저 나온 쌍을 골라요.
        assert_eq!((p.distance, p.source.label, p.sink.label), (2, "env", "fetch"));

        // 같은 줄이 5만 번 걸리는 파일: 모든 쌍을 비교하면 25억 번이에요.
        let many: Vec<u32> = (1..=50_000).collect();
        let (a, b) = ([hit("env", many.clone())], [hit("fetch", many)]);
        let started = std::time::Instant::now();
        assert_eq!(nearest(&a, &b).unwrap().distance, 0);
        assert!(started.elapsed().as_secs() < 2);
    }
}
