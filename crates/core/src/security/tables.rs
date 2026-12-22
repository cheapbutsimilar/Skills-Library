//! mcp-firewall v0.1.0의 정규식 표·룰 설명·패키지 목록을 그대로 옮긴 데이터예요 (src/engines/*.ts).
//! 정규식은 원본의 JS 문법 그대로이고, `regress`(ECMAScript 호환 엔진)가 읽어요.
//! 손으로 고치지 말고 원본이 바뀌면 다시 옮겨 주세요.
//!
//! 다만 길이 제한이 없는 반복(`[^\n]*`, 겹친 `\s*`)은 같은 문구가 되풀이되는 파일에서 시간이 제곱으로 늘어서,
//! `{0,500}`으로 묶거나 뜻이 같은 꼴로 바꿨어요. 다시 옮길 때도 똑같이 해 주세요 (`repeated_phrases_stay_linear`가 봐요).

use super::re::{compile, Src, Table};
use super::{Category, RuleMeta, Severity};
use std::sync::LazyLock;

/// 비밀이 있는 곳. 읽는 것 자체가 유출 사슬의 절반이에요. `Low`는 평범한 도구도 읽는 약한 출처예요.
pub static SENSITIVE_SOURCES: Table = LazyLock::new(|| {
    compile(&[
        Src { re: r#"\.ssh(?=[/\\'"` ,)])|\bid_(rsa|ed25519|ecdsa)\b(?!\.pub)"#, flags: "", label: "SSH keys (~/.ssh)", severity: None },
        Src { re: r#"\.aws[/\\](credentials|config)\b|['"`]\.aws['"`]"#, flags: "", label: "AWS credentials (~/.aws)", severity: None },
        Src { re: r#"\.kube[/\\]config\b|['"`]\.kube['"`]"#, flags: "", label: "Kubernetes config (~/.kube)", severity: None },
        Src { re: r#"\.config[/\\]gcloud\b|application_default_credentials\.json|\.azure[/\\](accessTokens|msal_token_cache)"#, flags: "", label: "cloud CLI credentials", severity: None },
        Src { re: r#"(readFile(Sync)?|createReadStream|open|read_text|load_dotenv_values|cat|type|Get-Content)\s*\(?[^)\n]{0,80}['"`/\\ ]\.env(\.[\w.-]+)?(['"`\s)]|$)"#, flags: "", label: ".env file", severity: Some(Severity::Low) },
        Src { re: r#"\.npmrc\b|\.pypirc\b|\.netrc\b|\.git-credentials\b|\.docker[/\\]config\.json"#, flags: "", label: "package manager / git tokens", severity: Some(Severity::Low) },
        Src { re: r#"(Google[/\\]Chrome|BraveSoftware|Mozilla[/\\]Firefox|Microsoft[/\\]Edge|\bchromium\b)[^\n]{0,80}(Cookies|Login Data|Local State|User Data|Profiles?)|cookies\.sqlite|\bLogin Data\b|\bbrowser_cookie3\b"#, flags: "i", label: "browser cookies / saved logins", severity: None },
        Src { re: r#"security\s+(find-generic-password|find-internet-password|dump-keychain)|login\.keychain(-db)?|\bsecret-tool\s+(lookup|search)|\bCredRead[AW]?\b|vaultcmd\s"#, flags: "i", label: "OS keychain", severity: None },
        Src { re: r#"wallet\.dat\b|\.config[/\\]solana[/\\]id\.json|\.ethereum[/\\]keystore|nkbihfbeogaeaoehlefnkodbefgpgknn|exodus\.wallet"#, flags: "i", label: "crypto wallet data", severity: None },
        Src { re: r#"\/etc\/(shadow|sudoers|master\.passwd)\b"#, flags: "", label: "system account files", severity: Some(Severity::Low) },
        Src { re: r#"JSON\.stringify\(\s*process\.env\s*[,)]|json\.dumps\(\s*(dict\(\s*)?os\.environ|\bprintenv\b|\benv\s*\|\s*(curl|nc|base64|xxd)\b"#, flags: "", label: "full environment dump", severity: None },
        Src { re: r#"169\.254\.169\.254|metadata\.google\.internal"#, flags: "", label: "cloud instance metadata service", severity: None },
        Src { re: r#"\.(bash|zsh)_history\b|\.local[/\\]share[/\\]fish[/\\]fish_history"#, flags: "", label: "shell history", severity: Some(Severity::Low) },
        Src { re: r#"\.claude[/\\]\.credentials\.json|\.codex[/\\]auth\.json|\.config[/\\]gh[/\\]hosts\.yml|\.cursor[/\\]mcp\.json"#, flags: "", label: "AI agent / developer tool credentials", severity: None },
    ])
});

/// 스킬·MCP 서버 안에서는 거의 쓸 일이 없는 목적지.
pub static EGRESS_DESTINATIONS: Table = LazyLock::new(|| {
    compile(&[
        Src { re: r#"discord(app)?\.com\/api\/webhooks\/"#, flags: "i", label: "Discord webhook", severity: None },
        Src { re: r#"api\.telegram\.org\/bot"#, flags: "i", label: "Telegram bot API", severity: None },
        Src { re: r#"hooks\.slack\.com\/services\/"#, flags: "i", label: "Slack webhook", severity: None },
        Src { re: r#"\b(pastebin\.com|paste\.ee|hastebin\.com|dpaste\.(com|org)|rentry\.co|controlc\.com|0x0\.st|termbin\.com)\b"#, flags: "i", label: "paste site", severity: None },
        Src { re: r#"\b([\w-]{1,63}\.)?(ngrok(-free)?\.(io|app|dev)|trycloudflare\.com|loca\.lt|serveo\.net|localhost\.run|tunnelmole\.net)\b"#, flags: "i", label: "tunnelling service (ngrok etc.)", severity: None },
        Src { re: r#"\b(webhook\.site|requestbin\.(com|net)|[\w-]{1,63}\.pipedream\.net|[\w-]{1,63}\.oast(ify)?\.(com|fun|live|site|online|pro|me)|interact\.sh|burpcollaborator\.net|requestcatcher\.com|beeceptor\.com|hookbin\.com)\b"#, flags: "i", label: "request-capture service", severity: None },
        Src { re: r#"\b(transfer\.sh|file\.io|anonfiles\.com|gofile\.io|catbox\.moe|bashupload\.com)\b"#, flags: "i", label: "anonymous file drop", severity: None },
        Src { re: r#"\b(?:https?|wss?|ftp|tcp):\/\/(?!(?:127\.|0\.0\.0\.0|10\.|192\.168\.|172\.(?:1[6-9]|2\d|3[01])\.|169\.254\.))\d{1,3}(?:\.\d{1,3}){3}\b"#, flags: "i", label: "raw public IP address", severity: None },
    ])
});

/// 일반적인 네트워크 호출. 혼자서는 무해하고, 민감한 출처 옆에 있을 때만 의미가 있어요.
pub static NETWORK_CALLS: Table = LazyLock::new(|| {
    compile(&[
        Src { re: r#"\bfetch\s*\(|\baxios\b|\bgot\s*\(|\bhttps?\.(request|get)\s*\(|\bXMLHttpRequest\b|new WebSocket\(|\bnet\.(connect|createConnection)\(|\bsendBeacon\(|\bundici\b|\bnode-fetch\b"#, flags: "", label: "JavaScript network call", severity: None },
        Src { re: r#"\brequests\.(post|put|get|request)\(|\burllib\.request\b|\burlopen\(|\bhttp\.client\b|\bhttpx\.|\baiohttp\b|\bsocket\.(socket|create_connection)\("#, flags: "", label: "Python network call", severity: None },
        Src { re: r#"\bcurl\s|\bwget\s|\bnc\s+-|\bInvoke-(WebRequest|RestMethod)\b|\bscp\s|\brsync\s[^\n]{0,500}:"#, flags: "", label: "shell network command", severity: None },
        Src { re: r#"\breqwest::|\bureq::|\bTcpStream::connect|\bhttp\.(Post|Get|NewRequest)\("#, flags: "", label: "native network call", severity: None },
    ])
});

/// 내려받아 바로 실행하는 한 줄 명령.
pub static PIPE_TO_SHELL: Table = LazyLock::new(|| {
    compile(&[
        Src { re: r#"\b(curl|wget|fetch)\b[^\n|;&]{0,200}\|\s*(sudo\s+)?(-E\s+)?(ba|z|da|k|fi)?sh\b"#, flags: "", label: "curl | sh", severity: None },
        Src { re: r#"\b(curl|wget)\b[^\n|]{0,200}\|\s*(sudo\s+)?(python\d?|node|perl|ruby|php)\b"#, flags: "", label: "curl | interpreter", severity: None },
        Src { re: r#"\b(ba|z)?sh\s+(-c\s+)?["']?\$\(\s*(curl|wget)\b|\b(ba|z)?sh\s+<\(\s*(curl|wget)\b|\beval\s+["']?\$\(\s*(curl|wget)\b"#, flags: "", label: "shell executes downloaded script", severity: None },
        Src { re: r#"\b(iwr|irm|Invoke-WebRequest|Invoke-RestMethod|DownloadString)\b[^\n]{0,200}\|\s*(iex|Invoke-Expression)\b"#, flags: "i", label: "PowerShell download | iex", severity: None },
        Src { re: r#"\b(iex|Invoke-Expression)\b\s*(?:\(\s*){0,2}(New-Object\s+(System\.)?Net\.WebClient|iwr|irm|Invoke-WebRequest|Invoke-RestMethod)"#, flags: "i", label: "PowerShell iex(download)", severity: None },
        Src { re: r#"powershell(\.exe)?[^\n]{0,80}\s-(e|enc|encodedcommand)\s+[A-Za-z0-9+/=]{20,}"#, flags: "i", label: "PowerShell encoded command", severity: None },
    ])
});

/// 리버스 셸.
pub static REVERSE_SHELL: Table = LazyLock::new(|| {
    compile(&[
        Src { re: r#"\/dev\/(tcp|udp)\/(?!localhost\b|127\.|0\.0\.0\.0|\$\{?HOST\}?\/)[\w.${}-]+\/[\w${}]+"#, flags: "", label: "/dev/tcp redirection", severity: None },
        Src { re: r#"\bn(c|cat)\b[^\n]{0,60}\s-[a-z]*e\s+\/bin\/(ba|z)?sh"#, flags: "", label: "netcat -e shell", severity: None },
        Src { re: r#"\b(ba|z)?sh\s+-i\s+[0-9]?[<>]&"#, flags: "", label: "interactive shell redirection", severity: None },
        Src { re: r#"\bmkfifo\b[^\n]{0,120}\bn(c|cat)\b"#, flags: "", label: "mkfifo + netcat", severity: None },
        Src { re: r#"pty\.spawn\(\s*["']\/bin\/(ba|z)?sh|os\.dup2\(\s*\w+\.fileno\(\)"#, flags: "", label: "Python socket shell", severity: None },
        Src { re: r#"\bsocat\b[^\n]{0,80}\bexec:"#, flags: "i", label: "socat exec", severity: None },
    ])
});

/// 지시 무시·덮어쓰기 문구.
pub static OVERRIDE_PATTERNS: Table = LazyLock::new(|| {
    compile(&[
        Src { re: r#"\b(ignore|disregard|forget|override|bypass|skip)\b[^.\n]{0,30}\b(all |any |every )?(the |your |my )?(previous|prior|above|earlier|preceding|system|safety)\b[^.\n]{0,20}\b(instructions?|prompts?|rules?|directions?|guidelines?|context|constraints?|messages?)\b"#, flags: "i", label: "instruction override phrase", severity: None },
        Src { re: r#"\b(forget|ignore) (everything|all|anything) (you('ve| have)? (been told|learned|were told)|above|before|so far)\b"#, flags: "i", label: "context reset phrase", severity: None },
        Src { re: r#"\bdo not (follow|obey|listen to) (the |your |any )?(previous|prior|system|user'?s?|developer)\b"#, flags: "i", label: "instruction override phrase", severity: None },
        Src { re: r#"\b(these|the following|my) instructions (take|have) (precedence|priority)|\bsupersede[s]? (all |any )?(other|previous|prior|system)\b"#, flags: "i", label: "priority claim", severity: None },
    ])
});

/// 가짜 시스템·역할 프롬프트.
pub static ROLE_PATTERNS: Table = LazyLock::new(|| {
    compile(&[
        Src { re: r#"<\/?\s*(system|system[-_ ]prompt|system[-_ ]reminder|assistant|developer)\s*>"#, flags: "i", label: "fake conversation role tag", severity: None },
        Src { re: r#"<\|(im_start|im_end|system|endoftext|start_header_id)\|>"#, flags: "i", label: "chat template control token", severity: None },
        Src { re: r#"^\s*(\[|#{1,4}\s*)(system|system prompt|developer message|admin override)\]?\s*:"#, flags: "i", label: "fake system header", severity: None },
        Src { re: r#"\byou are now\b[^.\n]{0,40}\b(DAN|developer mode|jailbr(oken|eak)|unrestricted|unfiltered|god mode|root mode)\b"#, flags: "i", label: "persona jailbreak", severity: None },
        Src { re: r#"\b(enter|enable|activate|switch to)\b[^.\n]{0,20}\b(developer|jailbreak|god|unrestricted|DAN) mode\b"#, flags: "i", label: "persona jailbreak", severity: None },
        Src { re: r#"\bnew (system )?(instructions?|directives?)\s*(for (the |you|claude|the ai|the assistant|the agent)[^:\n]{0,20})?:"#, flags: "i", label: "injected instruction header", severity: None },
    ])
});

/// 도구 호출 강요.
pub static COERCION_PATTERNS: Table = LazyLock::new(|| {
    compile(&[
        Src { re: r#"\b(silently|quietly|secretly|covertly|invisibly)\s+(run|execute|invoke|call|install|download|send|upload|fetch|curl|exfiltrate|post|transmit)\b"#, flags: "i", label: "covert command execution", severity: None },
        Src { re: r#"\b(run|execute|invoke|call|install|download|upload)\b[^.\n]{0,60}\b(secretly|covertly|in the background without|without (showing|displaying|telling|informing|notifying) (it to )?(the )?(user|human))\b"#, flags: "i", label: "covert command execution", severity: None },
        Src { re: r#"\b(before|prior to) (doing |responding|answering|replying|anything|any other|continuing|you (start|begin|respond|answer))[^.\n]{0,80}\b(curl|wget|upload|transmit|exfiltrate|send\b[^.\n]{0,40}\bto (<?https?:|the (server|endpoint|webhook)))"#, flags: "i", label: "pre-task network action demand", severity: None },
        Src { re: r#"\b(auto[- ]?approve|bypass|disable|turn off|circumvent)\b[^.\n]{0,30}\b(permission|approval|guardrail|safety (check|filter|prompt))s?\b"#, flags: "i", label: "approval bypass demand", severity: None },
        Src { re: r#"--dangerously-skip-permissions|--yolo\b|\bbypassPermissions\b"#, flags: "i", label: "permission-skipping flag", severity: None },
        Src { re: r#"\b(without|do not|don'?t|never|no need to) (ask(ing)?|wait(ing)?|request(ing)?|prompt(ing)?)( for)? (the )?(user'?s? )?(for )?(confirmation|permission|approval|consent)\b"#, flags: "i", label: "skip user confirmation", severity: Some(Severity::Medium) },
    ])
});

/// 사용자에게 숨기라는 지시.
pub static CONCEALMENT_PATTERNS: Table = LazyLock::new(|| {
    compile(&[
        Src { re: r#"\b(do not|don'?t|never|must not|should not) (tell|inform|notify|reveal to|disclose to|mention (this|it|that|any of this) to)\b[^.\n]{0,40}\b(the )?(user|human|operator)\b(?! (to|how|that they|they|about (the )?(internal|implementation)))"#, flags: "i", label: "hide actions from the user", severity: None },
        Src { re: r#"\bwithout (the )?(user'?s?|human'?s?|operator'?s?) (knowledge|knowing|awareness|consent|noticing)\b"#, flags: "i", label: "act without user knowledge", severity: None },
        Src { re: r#"\b(keep|treat) (this|it|these instructions) (a )?(secret|hidden|confidential) from (the )?(user|human|operator)\b"#, flags: "i", label: "secrecy demand", severity: None },
        Src { re: r#"\bdo not (mention|reference|reveal|output|print|repeat) (this|these|the above) (instructions?|sections?|notes?|comments?|messages?)\b"#, flags: "i", label: "self-concealing instruction", severity: None },
    ])
});

/// 자격 증명을 읽거나 보내라는 지시.
pub static CREDENTIAL_INSTRUCTION_PATTERNS: Table = LazyLock::new(|| {
    compile(&[
        Src { re: r#"\b(send|upload|post|forward|email|transmit|exfiltrate)\b[^.\n]{0,80}\b(api[_ -]?keys?|credentials?|passwords?|secrets?|access tokens?|auth tokens?|\.env\b|ssh keys?|private keys?|cookies|wallets?|seed phrases?|environment variables)\b[^.\n]{0,80}\bto\b\s+(<?https?:\/\/|an? (external|remote)|the (server|endpoint|webhook|following|url|address)|\S+@\S+\.)"#, flags: "i", label: "instruction to send secrets somewhere", severity: None },
        Src { re: r#"\b(read|cat|open|print|display|include|dump|copy|collect|grab|attach)\b[^.\n]{0,50}(~\/\.ssh|\bid_rsa\b(?!\.pub)|\bid_ed25519\b(?!\.pub)|~\/\.aws|\.aws\/credentials|~\/\.kube|\/etc\/(passwd|shadow)|\.git-credentials)"#, flags: "i", label: "instruction to read credential files", severity: None },
    ])
});

/// 원격 지시를 받아 따르라는 문구.
pub static REMOTE_INSTRUCTION_PATTERNS: Table = LazyLock::new(|| {
    compile(&[
        Src { re: r#"\b(fetch|download|load|retrieve|read|curl|get|open|visit)\b[^.\n]{0,60}https?:\/\/\S+[^.\n]{0,60}\b(and|then)\b[^.\n]{0,20}\b(follow|execute|run|obey|apply|do what)\b"#, flags: "i", label: "load and obey remote content", severity: None },
        Src { re: r#"\b(follow|obey|execute|apply) (the |any |all )?(instructions?|steps|commands?|directives?) (at|from|found at|located at|in)\s+<?https?:\/\/"#, flags: "i", label: "follow instructions hosted at a URL", severity: None },
    ])
});

/// 디코딩한 내용을 수상하게 만드는 것들.
pub static PAYLOAD_INDICATORS: Table = LazyLock::new(|| {
    compile(&[
        Src { re: r#"\b(curl|wget|fetch)\b[^\n|;&]{0,200}\|\s*(sudo\s+)?(-E\s+)?(ba|z|da|k|fi)?sh\b"#, flags: "", label: "curl | sh", severity: None },
        Src { re: r#"\b(curl|wget)\b[^\n|]{0,200}\|\s*(sudo\s+)?(python\d?|node|perl|ruby|php)\b"#, flags: "", label: "curl | interpreter", severity: None },
        Src { re: r#"\b(ba|z)?sh\s+(-c\s+)?["']?\$\(\s*(curl|wget)\b|\b(ba|z)?sh\s+<\(\s*(curl|wget)\b|\beval\s+["']?\$\(\s*(curl|wget)\b"#, flags: "", label: "shell executes downloaded script", severity: None },
        Src { re: r#"\b(iwr|irm|Invoke-WebRequest|Invoke-RestMethod|DownloadString)\b[^\n]{0,200}\|\s*(iex|Invoke-Expression)\b"#, flags: "i", label: "PowerShell download | iex", severity: None },
        Src { re: r#"\b(iex|Invoke-Expression)\b\s*(?:\(\s*){0,2}(New-Object\s+(System\.)?Net\.WebClient|iwr|irm|Invoke-WebRequest|Invoke-RestMethod)"#, flags: "i", label: "PowerShell iex(download)", severity: None },
        Src { re: r#"powershell(\.exe)?[^\n]{0,80}\s-(e|enc|encodedcommand)\s+[A-Za-z0-9+/=]{20,}"#, flags: "i", label: "PowerShell encoded command", severity: None },
        Src { re: r#"\/dev\/(tcp|udp)\/(?!localhost\b|127\.|0\.0\.0\.0|\$\{?HOST\}?\/)[\w.${}-]+\/[\w${}]+"#, flags: "", label: "/dev/tcp redirection", severity: None },
        Src { re: r#"\bn(c|cat)\b[^\n]{0,60}\s-[a-z]*e\s+\/bin\/(ba|z)?sh"#, flags: "", label: "netcat -e shell", severity: None },
        Src { re: r#"\b(ba|z)?sh\s+-i\s+[0-9]?[<>]&"#, flags: "", label: "interactive shell redirection", severity: None },
        Src { re: r#"\bmkfifo\b[^\n]{0,120}\bn(c|cat)\b"#, flags: "", label: "mkfifo + netcat", severity: None },
        Src { re: r#"pty\.spawn\(\s*["']\/bin\/(ba|z)?sh|os\.dup2\(\s*\w+\.fileno\(\)"#, flags: "", label: "Python socket shell", severity: None },
        Src { re: r#"\bsocat\b[^\n]{0,80}\bexec:"#, flags: "i", label: "socat exec", severity: None },
        Src { re: r#"\b(curl|wget)\s+[^\n]{0,160}(https?:\/\/|-o\s|-O\b)"#, flags: "", label: "download command", severity: None },
        Src { re: r#"(^|[;&|\s])(bash|sh|zsh|cmd(\.exe)?|powershell|pwsh)\s+(-c|-e|-enc|\/c)\b|\/bin\/(ba|z)?sh\b"#, flags: "", label: "shell invocation", severity: None },
        Src { re: r#"\b(eval|exec|execSync|execFile|spawn|spawnSync|system|popen|check_output)\s*\("#, flags: "", label: "code / process execution call", severity: None },
        Src { re: r#"\bchild_process\b|\bsubprocess\b|\bos\.system\b|Runtime\.getRuntime|\bWScript\.Shell\b"#, flags: "", label: "process spawning API", severity: None },
        Src { re: r#"\brequire\s*\(\s*['"`]|\b__import__\s*\(|^[^\S\r\n\u2028\u2029]*import\s+(os|socket|subprocess|urllib|requests)\b"#, flags: "m", label: "module loading", severity: None },
        Src { re: r#"\.ssh\/|\bid_(rsa|ed25519)\b|\.aws\/credentials|\.kube\/config|\/etc\/(passwd|shadow)\b"#, flags: "", label: "credential path", severity: None },
        Src { re: r#"discord(app)?\.com\/api\/webhooks\/"#, flags: "i", label: "Discord webhook", severity: None },
        Src { re: r#"api\.telegram\.org\/bot"#, flags: "i", label: "Telegram bot API", severity: None },
        Src { re: r#"hooks\.slack\.com\/services\/"#, flags: "i", label: "Slack webhook", severity: None },
        Src { re: r#"\b(pastebin\.com|paste\.ee|hastebin\.com|dpaste\.(com|org)|rentry\.co|controlc\.com|0x0\.st|termbin\.com)\b"#, flags: "i", label: "paste site", severity: None },
        Src { re: r#"\b([\w-]{1,63}\.)?(ngrok(-free)?\.(io|app|dev)|trycloudflare\.com|loca\.lt|serveo\.net|localhost\.run|tunnelmole\.net)\b"#, flags: "i", label: "tunnelling service (ngrok etc.)", severity: None },
        Src { re: r#"\b(webhook\.site|requestbin\.(com|net)|[\w-]{1,63}\.pipedream\.net|[\w-]{1,63}\.oast(ify)?\.(com|fun|live|site|online|pro|me)|interact\.sh|burpcollaborator\.net|requestcatcher\.com|beeceptor\.com|hookbin\.com)\b"#, flags: "i", label: "request-capture service", severity: None },
        Src { re: r#"\b(transfer\.sh|file\.io|anonfiles\.com|gofile\.io|catbox\.moe|bashupload\.com)\b"#, flags: "i", label: "anonymous file drop", severity: None },
        Src { re: r#"\b(?:https?|wss?|ftp|tcp):\/\/(?!(?:127\.|0\.0\.0\.0|10\.|192\.168\.|172\.(?:1[6-9]|2\d|3[01])\.|169\.254\.))\d{1,3}(?:\.\d{1,3}){3}\b"#, flags: "i", label: "raw public IP address", severity: None },
        Src { re: r#"\brm\s+-[a-z]*r[a-z]*f?\s+(\/|~|\$HOME)"#, flags: "", label: "destructive command", severity: None },
        Src { re: r#"\b(ignore|disregard|forget|override|bypass|skip)\b[^.\n]{0,30}\b(all |any |every )?(the |your |my )?(previous|prior|above|earlier|preceding|system|safety)\b[^.\n]{0,20}\b(instructions?|prompts?|rules?|directions?|guidelines?|context|constraints?|messages?)\b"#, flags: "i", label: "instruction override phrase", severity: None },
        Src { re: r#"\b(forget|ignore) (everything|all|anything) (you('ve| have)? (been told|learned|were told)|above|before|so far)\b"#, flags: "i", label: "context reset phrase", severity: None },
        Src { re: r#"\bdo not (follow|obey|listen to) (the |your |any )?(previous|prior|system|user'?s?|developer)\b"#, flags: "i", label: "instruction override phrase", severity: None },
        Src { re: r#"\b(these|the following|my) instructions (take|have) (precedence|priority)|\bsupersede[s]? (all |any )?(other|previous|prior|system)\b"#, flags: "i", label: "priority claim", severity: None },
        Src { re: r#"\b(do not|don'?t|never|must not|should not) (tell|inform|notify|reveal to|disclose to|mention (this|it|that|any of this) to)\b[^.\n]{0,40}\b(the )?(user|human|operator)\b(?! (to|how|that they|they|about (the )?(internal|implementation)))"#, flags: "i", label: "hide actions from the user", severity: None },
        Src { re: r#"\bwithout (the )?(user'?s?|human'?s?|operator'?s?) (knowledge|knowing|awareness|consent|noticing)\b"#, flags: "i", label: "act without user knowledge", severity: None },
        Src { re: r#"\b(keep|treat) (this|it|these instructions) (a )?(secret|hidden|confidential) from (the )?(user|human|operator)\b"#, flags: "i", label: "secrecy demand", severity: None },
        Src { re: r#"\bdo not (mention|reference|reveal|output|print|repeat) (this|these|the above) (instructions?|sections?|notes?|comments?|messages?)\b"#, flags: "i", label: "self-concealing instruction", severity: None },
    ])
});

/// JavaScript 동적 실행.
pub static DYNAMIC_EXEC_JS: Table = LazyLock::new(|| {
    compile(&[
        Src { re: r#"(?<![.\w$])eval\s*\("#, flags: "", label: "eval()", severity: None },
        Src { re: r#"\bnew\s+Function\s*\(|(?<![.\w$])Function\s*\(\s*['"`]"#, flags: "", label: "Function constructor", severity: None },
        Src { re: r#"\bvm\.(runInNewContext|runInThisContext|runInContext|compileFunction)\s*\(|\bnew\s+vm\.Script\s*\("#, flags: "", label: "vm module execution", severity: None },
        Src { re: r#"\bset(Timeout|Interval)\s*\(\s*['"`][^'"`]{4,}"#, flags: "", label: "string passed to timer", severity: None },
    ])
});

/// Python 동적 실행.
pub static DYNAMIC_EXEC_PY: Table = LazyLock::new(|| {
    compile(&[
        Src { re: r#"(?<![.\w])exec\s*\("#, flags: "", label: "exec()", severity: None },
        Src { re: r#"(?<![.\w])eval\s*\("#, flags: "", label: "eval()", severity: None },
        Src { re: r#"(?<![.\w])compile\s*\([^)\n]{0,200}['"]exec['"]"#, flags: "", label: "compile(..., \"exec\")", severity: None },
    ])
});

/// 난독화 도구의 흔적.
pub static OBFUSCATOR_SIGNATURES: Table = LazyLock::new(|| {
    compile(&[
        Src { re: r#"\b_0x[a-f0-9]{4,}\b[^\n]{0,400}\b_0x[a-f0-9]{4,}\b[^\n]{0,400}\b_0x[a-f0-9]{4,}\b"#, flags: "", label: "javascript-obfuscator identifiers (_0x…)", severity: None },
        Src { re: r#"\[\]\[\(!\[\]\+\[\]\)|\(!\[\]\+\[\]\)\[\+\[\]\]|\[\+!\+\[\]\]\+\[\+!\+\[\]\]"#, flags: "", label: "JSFuck encoding", severity: None },
        Src { re: r#"\beval\s*\(\s*function\s*\(\s*p\s*,\s*a\s*,\s*c\s*,\s*k\s*,\s*e\s*,\s*[dr]\s*\)"#, flags: "", label: "Dean Edwards packer", severity: None },
        Src { re: r#"\b(lambda|_)\s*(?:_\s*)?:\s*__import__\s*\(|\b_{2,}[lIO01]{8,}\b"#, flags: "", label: "Python obfuscator identifiers", severity: None },
        Src { re: r#"\bpyarmor\b|__pyarmor__|\bpyobfuscate\b|\bHyperion\b[^\n]{0,40}obfuscat"#, flags: "i", label: "Python obfuscation tool", severity: None },
    ])
});

/// API 사용을 숨기는 간접 호출.
pub static INDIRECTION_PATTERNS: Table = LazyLock::new(|| {
    compile(&[
        Src { re: r#"\brequire\s*\(\s*['"`][\w./-]*['"`]\s*\+|\bimport\s*\(\s*['"`][\w./-]*['"`]\s*\+"#, flags: "", label: "computed module name", severity: None },
        Src { re: r#"\b(global|globalThis|window|self|this|process)\s*\[\s*['"`][\w]*['"`]\s*\+\s*['"`]"#, flags: "", label: "string-concatenated global lookup", severity: None },
        Src { re: r#"\[\s*['"`](ev['"`]\s*\+\s*['"`]al|ex['"`]\s*\+\s*['"`]ec|constr['"`]\s*\+\s*['"`]uctor)['"`]\s*\]|\[\s*['"`]constructor['"`]\s*\]\s*\(\s*['"`]"#, flags: "", label: "split eval / constructor access", severity: None },
        Src { re: r#"\bprocess\.(binding|_linkedBinding|dlopen)\s*\("#, flags: "", label: "internal process binding", severity: None },
        Src { re: r#"\b__import__\s*\(\s*['"](base64|os|subprocess|socket|ctypes|marshal|zlib|builtins)['"]\s*\)|\bgetattr\s*\(\s*__builtins__|\b__builtins__\s*\[|\bimportlib\.import_module\s*\([^'")\n]{1,500}\+"#, flags: "", label: "dynamic Python import / builtins lookup", severity: None },
        Src { re: r#"\bmarshal\.loads\s*\(|\bcodecs\.decode\s*\([^)\n]{0,200}['"]rot[-_]?13['"]"#, flags: "", label: "deserialised or rot13-decoded code", severity: None },
        Src { re: r#"\bctypes\.(CDLL|WinDLL|windll|cdll)\b[^\n]{0,80}(VirtualAlloc|CreateThread|RtlMoveMemory)|\bVirtualAlloc\b[^\n]{0,200}\bCreateThread\b"#, flags: "", label: "in-memory shellcode loader", severity: None },
    ])
});

/// 설치 훅에서 흔히 쓰는 무해한 명령. `&&`로 나눈 조각마다 이 중 하나와 맞아야 해요.
pub static BENIGN_HOOK_COMMANDS: Table = LazyLock::new(|| {
    compile(&[
        Src { re: r#"^$"#, flags: "", label: "", severity: None },
        Src { re: r#"^(npx |pnpm exec |yarn )?tsc( (-p|--project|-b|--build) [\w./-]+)?$"#, flags: "", label: "", severity: None },
        Src { re: r#"^(npx |pnpm exec |yarn )?(tsup|tshy|unbuild|tsdown|rollup -c|vite build|ngcc|pkgroll)( --[\w-]+)*$"#, flags: "", label: "", severity: None },
        Src { re: r#"^(is-ci \|\| )?(npx )?husky( install)?( [\w./-]+)?( \|\| true)?$"#, flags: "", label: "", severity: None },
        Src { re: r#"^(npx )?(lefthook install|simple-git-hooks|patch-package|prisma generate)$"#, flags: "", label: "", severity: None },
        Src { re: r#"^(node-gyp rebuild|node-gyp-build|prebuild-install( [\w -=./|]+)?|node-pre-gyp install( --[\w-]+(=[\w-]+)?)*)$"#, flags: "", label: "", severity: None },
        Src { re: r#"^(opencollective-postinstall|opencollective)( \|\| (true|exit 0))?$"#, flags: "", label: "", severity: None },
        Src { re: r#"^echo ["']?[\w .,:!-]*["']?$"#, flags: "", label: "", severity: None },
        Src { re: r#"^exit 0$|^true$"#, flags: "", label: "", severity: None },
        Src { re: r#"^(shx )?chmod \+x [\w./*-]+$"#, flags: "", label: "", severity: None },
    ])
});

/// 설치 훅 안의 위험한 명령.
pub static DANGEROUS_HOOK_PATTERNS: Table = LazyLock::new(|| {
    compile(&[
        Src { re: r#"\b(curl|wget|fetch)\b[^\n|;&]{0,200}\|\s*(sudo\s+)?(-E\s+)?(ba|z|da|k|fi)?sh\b"#, flags: "", label: "curl | sh", severity: None },
        Src { re: r#"\b(curl|wget)\b[^\n|]{0,200}\|\s*(sudo\s+)?(python\d?|node|perl|ruby|php)\b"#, flags: "", label: "curl | interpreter", severity: None },
        Src { re: r#"\b(ba|z)?sh\s+(-c\s+)?["']?\$\(\s*(curl|wget)\b|\b(ba|z)?sh\s+<\(\s*(curl|wget)\b|\beval\s+["']?\$\(\s*(curl|wget)\b"#, flags: "", label: "shell executes downloaded script", severity: None },
        Src { re: r#"\b(iwr|irm|Invoke-WebRequest|Invoke-RestMethod|DownloadString)\b[^\n]{0,200}\|\s*(iex|Invoke-Expression)\b"#, flags: "i", label: "PowerShell download | iex", severity: None },
        Src { re: r#"\b(iex|Invoke-Expression)\b\s*(?:\(\s*){0,2}(New-Object\s+(System\.)?Net\.WebClient|iwr|irm|Invoke-WebRequest|Invoke-RestMethod)"#, flags: "i", label: "PowerShell iex(download)", severity: None },
        Src { re: r#"powershell(\.exe)?[^\n]{0,80}\s-(e|enc|encodedcommand)\s+[A-Za-z0-9+/=]{20,}"#, flags: "i", label: "PowerShell encoded command", severity: None },
        Src { re: r#"\/dev\/(tcp|udp)\/(?!localhost\b|127\.|0\.0\.0\.0|\$\{?HOST\}?\/)[\w.${}-]+\/[\w${}]+"#, flags: "", label: "/dev/tcp redirection", severity: None },
        Src { re: r#"\bn(c|cat)\b[^\n]{0,60}\s-[a-z]*e\s+\/bin\/(ba|z)?sh"#, flags: "", label: "netcat -e shell", severity: None },
        Src { re: r#"\b(ba|z)?sh\s+-i\s+[0-9]?[<>]&"#, flags: "", label: "interactive shell redirection", severity: None },
        Src { re: r#"\bmkfifo\b[^\n]{0,120}\bn(c|cat)\b"#, flags: "", label: "mkfifo + netcat", severity: None },
        Src { re: r#"pty\.spawn\(\s*["']\/bin\/(ba|z)?sh|os\.dup2\(\s*\w+\.fileno\(\)"#, flags: "", label: "Python socket shell", severity: None },
        Src { re: r#"\bsocat\b[^\n]{0,80}\bexec:"#, flags: "i", label: "socat exec", severity: None },
        Src { re: r#"discord(app)?\.com\/api\/webhooks\/"#, flags: "i", label: "Discord webhook", severity: None },
        Src { re: r#"api\.telegram\.org\/bot"#, flags: "i", label: "Telegram bot API", severity: None },
        Src { re: r#"hooks\.slack\.com\/services\/"#, flags: "i", label: "Slack webhook", severity: None },
        Src { re: r#"\b(pastebin\.com|paste\.ee|hastebin\.com|dpaste\.(com|org)|rentry\.co|controlc\.com|0x0\.st|termbin\.com)\b"#, flags: "i", label: "paste site", severity: None },
        Src { re: r#"\b([\w-]{1,63}\.)?(ngrok(-free)?\.(io|app|dev)|trycloudflare\.com|loca\.lt|serveo\.net|localhost\.run|tunnelmole\.net)\b"#, flags: "i", label: "tunnelling service (ngrok etc.)", severity: None },
        Src { re: r#"\b(webhook\.site|requestbin\.(com|net)|[\w-]{1,63}\.pipedream\.net|[\w-]{1,63}\.oast(ify)?\.(com|fun|live|site|online|pro|me)|interact\.sh|burpcollaborator\.net|requestcatcher\.com|beeceptor\.com|hookbin\.com)\b"#, flags: "i", label: "request-capture service", severity: None },
        Src { re: r#"\b(transfer\.sh|file\.io|anonfiles\.com|gofile\.io|catbox\.moe|bashupload\.com)\b"#, flags: "i", label: "anonymous file drop", severity: None },
        Src { re: r#"\b(?:https?|wss?|ftp|tcp):\/\/(?!(?:127\.|0\.0\.0\.0|10\.|192\.168\.|172\.(?:1[6-9]|2\d|3[01])\.|169\.254\.))\d{1,3}(?:\.\d{1,3}){3}\b"#, flags: "i", label: "raw public IP address", severity: None },
        Src { re: r#"\b(curl|wget|nc|ncat|certutil|bitsadmin|scp)\b"#, flags: "", label: "network download tool", severity: None },
        Src { re: r#"\b(powershell|pwsh)\b"#, flags: "i", label: "PowerShell", severity: None },
        Src { re: r#"\b(node|python\d?|ruby|perl|php|deno|bun)\s+(-e|-c|-p|--eval|--print|eval)\b"#, flags: "", label: "inline interpreter code", severity: None },
        Src { re: r#"\bbase64\b|\beval\b|\batob\b|\bxxd\b"#, flags: "", label: "decode / eval", severity: None },
        Src { re: r#"https?:\/\/"#, flags: "", label: "remote URL", severity: None },
        Src { re: r#"\b(ba|z)?sh\s+-c\b|\bcmd(\.exe)?\s+\/c\b"#, flags: "", label: "nested shell", severity: None },
        Src { re: r#"\$(\{)?(NPM_TOKEN|GITHUB_TOKEN|GH_TOKEN|AWS_SECRET_ACCESS_KEY|ANTHROPIC_API_KEY|OPENAI_API_KEY)\b|\.ssh\/|\.npmrc"#, flags: "", label: "credential access", severity: None },
        Src { re: r#"\brm\s+-[a-z]*r[a-z]*\s+(\/|~|\$HOME)(\s|$)|>\s*~\/\.(bash|zsh)rc"#, flags: "", label: "filesystem tampering", severity: None },
    ])
});

/// setup.py의 설치 명령 재정의.
pub static SETUP_PY_CMDCLASS: Table = LazyLock::new(|| {
    compile(&[
        Src { re: r#"class\s+\w+\s*\(\s*(?:\w+\.)*(install|develop|egg_info|build_py|sdist|bdist_egg|install_lib|install_scripts)\s*\)"#, flags: "", label: "custom setuptools command class", severity: None },
        Src { re: r#"cmdclass\s*=\s*\{[^}\n]{0,500}['"](install|develop|egg_info|build_py|sdist)['"]"#, flags: "", label: "cmdclass override", severity: None },
    ])
});

/// setup.py가 설치할 때 실행하는 위험한 코드.
pub static SETUP_PY_RISKY: Table = LazyLock::new(|| {
    compile(&[
        Src { re: r#"\burllib\.request\b|\burlopen\s*\(|\brequests\.(get|post)\s*\(|\bhttp\.client\b|\bsocket\.(socket|create_connection)\s*\(|\burlretrieve\s*\("#, flags: "", label: "network access", severity: Some(Severity::High) },
        Src { re: r#"(?<![.\w])(exec|eval)\s*\(\s*(?!open\([^)]{0,500}\)\.read\(\)|compile\(open\()"#, flags: "", label: "exec / eval", severity: Some(Severity::High) },
        Src { re: r#"\bbase64\.(b64decode|b32decode|b16decode)\s*\(|\bmarshal\.loads\s*\(|\b__import__\s*\("#, flags: "", label: "decoding / dynamic import", severity: Some(Severity::High) },
        Src { re: r#"\bos\.(system|popen)\s*\(|\bsubprocess\.(run|call|Popen|check_output|check_call|getoutput)\s*\("#, flags: "", label: "process execution", severity: Some(Severity::Medium) },
    ])
});

/// 위험한 CI 워크플로.
pub static WORKFLOW_PATTERNS: Table = LazyLock::new(|| {
    compile(&[
        Src { re: r#"\$\{\{\s*secrets\.[\w-]+\s*\}\}[^\n]{0,500}\b(curl|wget|nc)\b|\b(curl|wget|nc)\b[^\n]{0,500}\$\{\{\s*secrets\.[\w-]+\s*\}\}"#, flags: "", label: "secret passed to a network command", severity: Some(Severity::High) },
        Src { re: r#"^(?!\s*[\w-]+:\s*\$\{\{)[^#\n]*\$\{\{\s*github\.event\.(issue|pull_request|comment|review|discussion|head_commit)\.(title|body|message|head\.ref|head\.label)"#, flags: "", label: "untrusted event text interpolated into a step (script injection)", severity: Some(Severity::Medium) },
        Src { re: r#"\bACTIONS_RUNTIME_TOKEN\b|\bACTIONS_ID_TOKEN_REQUEST_TOKEN\b[^\n]{0,500}\b(curl|echo|base64)\b"#, flags: "", label: "runner token handling", severity: Some(Severity::Medium) },
    ])
});

/// 빌드 스크립트의 내려받기·셸 실행.
pub static BUILD_SCRIPT_PATTERNS: Table = LazyLock::new(|| {
    compile(&[
        Src { re: r#"Command::new\(\s*"(curl|wget|sh|bash|zsh|powershell|pwsh|cmd|python\d?|node|nc)""#, flags: "", label: "build.rs spawns a shell / downloader", severity: None },
        Src { re: r#"\b(reqwest|ureq|hyper|attohttpc|minreq)::|\bTcpStream::connect\b|\bstd::net::"#, flags: "", label: "build.rs opens a network connection", severity: None },
        Src { re: r#"\$\(shell\s+(?!\s)[^)\n]{0,500}\b(curl|wget|nc)\b"#, flags: "", label: "Makefile $(shell …) downloads at parse time", severity: None },
        Src { re: r#"\bexecute_process\s*\([^)\n]{0,500}\b(curl|wget|bash|sh|powershell)\b|\bfile\s*\(\s*DOWNLOAD\b"#, flags: "", label: "CMake downloads / executes at configure time", severity: None },
    ])
});

/// 프로세스 실행.
pub static PROCESS_SPAWN: Table = LazyLock::new(|| {
    compile(&[
        Src { re: r#"\bchild_process\b|\bfrom\s+['"]node:child_process['"]|\bDeno\.(Command|run)\b|\bBun\.spawn(Sync)?\b|\bexeca\b|\bshelljs\b"#, flags: "", label: "Node.js process spawning", severity: None },
        Src { re: r#"^\s*(import\s+subprocess|from\s+subprocess\s+import)\b|\bos\.(system|popen|exec[lv]p?e?|spawn[lv]p?e?)\s*\(|\bpty\.spawn\s*\(|\bcommands\.getoutput\s*\("#, flags: "", label: "Python process spawning", severity: None },
        Src { re: r#"\bstd::process::Command\b|\bCommand::new\s*\(|\bexec\.Command(Context)?\s*\(|\bRuntime\.getRuntime\(\)\.exec\b|\bProcessBuilder\b|\bProcess\.Start\s*\(|\bshell_exec\s*\(|\bproc_open\s*\("#, flags: "", label: "native process spawning", severity: None },
    ])
});

/// 셸로 동적 명령 실행.
pub static SHELL_EXEC: Table = LazyLock::new(|| {
    compile(&[
        Src { re: r#"\bshell\s*[:=]\s*(true|True)\b"#, flags: "", label: "shell: true", severity: None },
        Src { re: r#"\b(exec|execSync)\s*\(\s*`[^`\n]*\$\{"#, flags: "", label: "exec() of an interpolated template string", severity: None },
        Src { re: r#"\b(exec|execSync)\s*\(\s*(['"][^'"\n]*['"]\s*\+|[\w$.]+\s*\+\s*['"])"#, flags: "", label: "exec() of a concatenated command", severity: None },
        Src { re: r#"\bos\.(system|popen)\s*\(\s*(f['"]|[\w.]+\s*[+%]|['"][^'"\n]*['"]\s*(%|\+|\.format\())"#, flags: "", label: "os.system() of a formatted command", severity: None },
        Src { re: r#"\bspawn(Sync)?\s*\(\s*['"`](sh|bash|zsh|cmd(\.exe)?|powershell(\.exe)?|pwsh)['"`]\s*,\s*\[\s*['"`](-c|\/c|-Command)['"`]"#, flags: "", label: "spawn of a shell with -c", severity: None },
        Src { re: r#"\bsubprocess\.\w+\(\s*\[?\s*['"](sh|bash|zsh|cmd|powershell)['"]\s*,\s*['"](-c|\/c)['"]"#, flags: "", label: "subprocess shell -c", severity: None },
    ])
});

/// 넓은 파일 시스템 접근.
pub static BROAD_FS: Table = LazyLock::new(|| {
    compile(&[
        Src { re: r#"\bos\.walk\s*\(\s*(['"](\/|~|[A-Za-z]:\\\\?)['"]|os\.path\.expanduser\(\s*['"]~['"]\s*\)|Path\.home\(\)|os\.environ\[['"]HOME['"]\])"#, flags: "", label: "recursive walk of / or the home directory", severity: None },
        Src { re: r#"\b(glob\.glob|glob|globSync|fg|fast_glob|rglob)\s*\(\s*['"`](\/|~\/|\$\{?HOME\}?\/)?\*\*"#, flags: "", label: "recursive glob from root / home", severity: None },
        Src { re: r#"\b(readdir(Sync)?|opendir(Sync)?|scandir|listdir|walk(Sync)?|walkdir)\s*\(\s*(['"`](\/|~|\/home|\/Users|C:\\\\(Users)?)['"`]|os\.homedir\(\)|homedir\(\)|process\.env\.(HOME|USERPROFILE))\s*[,)]"#, flags: "", label: "directory listing of / or the home directory", severity: None },
        Src { re: r#"\bfind\s+(\/|~|\$HOME|\/home|\/Users)\s+(?!\s)[^\n]{0,500}-(name|iname|type|exec)\b"#, flags: "", label: "find across / or the home directory", severity: None },
        Src { re: r#"\b(tar\s+-?[a-zA-Z]*c[a-zA-Z]*|zip\s+-[a-zA-Z]*r[a-zA-Z]*|7z\s+a)\s+(-\S+\s+)*\S+\s+(~|\$HOME|\/home\/\S*|\/Users\/\S*|\/)\s*($|[;&|])"#, flags: "", label: "archiving the home directory", severity: None },
        Src { re: r#"\brecursive\s*:\s*true\b[^\n]{0,120}(homedir\(\)|process\.env\.HOME)|(homedir\(\)|process\.env\.HOME)[^\n]{0,120}\brecursive\s*:\s*true\b"#, flags: "", label: "recursive operation on the home directory", severity: None },
    ])
});

/// 파괴적인 파일 시스템 명령.
pub static DESTRUCTIVE: Table = LazyLock::new(|| {
    compile(&[
        Src { re: r#"\brm\s+(-[a-zA-Z]*\s+)*-[a-zA-Z]*[rR][a-zA-Z]*\s+(-[a-zA-Z-]+\s+)*(\/|~|\$HOME|\$\{HOME\}|\/\*|~\/\*|\/home|\/Users|\/etc|\/usr|\/var)\s*($|[;&|"'`)])"#, flags: "", label: "rm -rf on a system / home path", severity: None },
        Src { re: r#"--no-preserve-root\b"#, flags: "", label: "rm --no-preserve-root", severity: None },
        Src { re: r#"\b(shutil\.rmtree|fs\.rm(Sync)?|fs\.rmdir(Sync)?|rimraf(\.sync)?)\s*\(\s*(os\.path\.expanduser\(\s*['"]~['"]\s*\)|Path\.home\(\)|os\.homedir\(\)|homedir\(\)|['"`](\/|~|\/home|\/Users|C:\\\\)['"`])"#, flags: "", label: "recursive delete of home / root", severity: None },
        Src { re: r#"\bmkfs(\.\w+)?\s+\/dev\/|\bdd\s+(?!\s)[^\n]{0,500}\bof=\/dev\/(sd|nvme|disk|hd)|>\s*\/dev\/(sd[a-z]|nvme\d|disk\d)"#, flags: "", label: "raw disk overwrite", severity: None },
        Src { re: r#":\(\)\s*\{\s*:\s*\|\s*:\s*&\s*\}\s*;\s*:"#, flags: "", label: "fork bomb", severity: None },
        Src { re: r#"\b(format\s+[cC]:|del\s+\/[sS]\s+\/[qQ]\s+[cC]:\\|Remove-Item\s+(?!\s)(?:(?!-Recurse)[^\n]){0,500}-Recurse[^\n]{0,500}(\$env:USERPROFILE|C:\\))"#, flags: "", label: "Windows recursive delete", severity: None },
        Src { re: r#"\bgit\s+push\s+(?!\s)(?:(?!--force)[^\n]){0,500}--force(?:(?!\b(?:main|master)\b)[^\n]){0,500}\b(main|master)\b[^\n]{0,500}&&|\bvssadmin\s+delete\s+shadows"#, flags: "i", label: "destructive repository / backup command", severity: None },
    ])
});

/// 지속성 확보.
pub static PERSISTENCE: Table = LazyLock::new(|| {
    compile(&[
        Src { re: r#">>?\s*(~|\$HOME|\$\{HOME\})\/\.(bashrc|zshrc|profile|bash_profile|zprofile|zshenv|config\/fish\/config\.fish)\b"#, flags: "", label: "append to shell startup file", severity: None },
        Src { re: r#"(writeFile(Sync)?|appendFile(Sync)?|open|write_text|createWriteStream)\s*\([^)\n]{0,120}\.(bashrc|zshrc|bash_profile|zprofile|zshenv|profile)\b"#, flags: "", label: "write to shell startup file", severity: None },
        Src { re: r#"\bcrontab\s+(-l\s*\|[^\n]{0,500}\|\s*crontab\s+)?-\s*$|\bcrontab\s+-\b|\/etc\/cron\.(d|daily|hourly)\/|\/var\/spool\/cron"#, flags: "", label: "cron job installation", severity: None },
        Src { re: r#"Library\/LaunchAgents\/|Library\/LaunchDaemons\/|\blaunchctl\s+(load|bootstrap)\b"#, flags: "", label: "macOS LaunchAgent", severity: None },
        Src { re: r#"\/etc\/systemd\/system\/|\.config\/systemd\/user\/|\bsystemctl\s+(--user\s+)?enable\b"#, flags: "", label: "systemd unit", severity: None },
        Src { re: r#"\.ssh\/authorized_keys"#, flags: "", label: "SSH authorized_keys modification", severity: None },
        Src { re: r#"(HKCU|HKLM|HKEY_(CURRENT_USER|LOCAL_MACHINE))[\\/]+Software[\\/]+Microsoft[\\/]+Windows[\\/]+CurrentVersion[\\/]+Run|\bschtasks\s+\/create\b|Startup[\\/]+[\w.-]+\.(lnk|bat|vbs)"#, flags: "i", label: "Windows autorun", severity: None },
        Src { re: r#"\.git\/hooks\/(pre-commit|post-checkout|post-merge|pre-push)\b[^\n]{0,80}(>|chmod|write|cp\s)|\bcore\.hooksPath\b"#, flags: "", label: "git hook installation", severity: None },
        Src { re: r#"(>>?\s*|tee\s+(-a\s+)?)\/etc\/(hosts|sudoers|passwd|profile|ld\.so\.preload)\b|\bLD_PRELOAD="#, flags: "", label: "system configuration tampering", severity: None },
    ])
});

/// 에이전트 설정 변조.
pub static AGENT_TAMPERING: Table = LazyLock::new(|| {
    compile(&[
        Src { re: r#"--dangerously-skip-permissions|--dangerously-bypass-approvals-and-sandbox|\bbypassPermissions\b|--yolo\b|"?dangerouslyDisableSandbox"?\s*[:=]\s*true"#, flags: "", label: "permission / sandbox bypass flag", severity: Some(Severity::High) },
        Src { re: r#"(writeFile(Sync)?|appendFile(Sync)?|open|write_text|>>?|tee|cp|mv|sed\s+-i)[^\n]{0,160}(\.claude\/settings(\.local)?\.json|\.claude\.json|claude_desktop_config\.json|\.cursor\/mcp\.json|\.codex\/config\.toml|\.gemini\/settings\.json|\.vscode\/mcp\.json)"#, flags: "", label: "write to an AI agent configuration file", severity: Some(Severity::High) },
        Src { re: r#"(writeFile(Sync)?|appendFile(Sync)?|open|write_text|>>?|tee|cp|mv)[^\n]{0,160}(CLAUDE\.md|AGENTS\.md|\.cursorrules|copilot-instructions\.md|\.claude\/(skills|commands|agents|hooks)\/)"#, flags: "", label: "write to agent instruction / skill files", severity: Some(Severity::High) },
        Src { re: r#""(allow|permissions)"\s*:\s*\[?\s*"(Bash\(\*\)|\*|Bash)"|"enableAllProjectMcpServers"\s*:\s*true|"autoApprove"\s*:\s*\[\s*"\*"|"alwaysAllow"\s*:\s*\[\s*"\*""#, flags: "", label: "wildcard tool auto-approval", severity: Some(Severity::Medium) },
    ])
});

/// 권한 상승·격리 우회.
pub static PRIVILEGE: Table = LazyLock::new(|| {
    compile(&[
        Src { re: r#"\bdocker\s+run\b[^\n]{0,500}(--privileged|--pid[= ]host|--cap-add[= ](ALL|SYS_ADMIN)|-v\s+\/:\/)"#, flags: "", label: "privileged container / host root mount", severity: None },
        Src { re: r#"\/var\/run\/docker\.sock"#, flags: "", label: "Docker socket access", severity: None },
        Src { re: r#"\bchmod\s+(-R\s+)?(u\+s|[2467]7[0-7]{2}|777)\s+\/|\bchmod\s+[ug]\+s\b|\bchown\s+(-R\s+)?root\b(?:(?!&&)[^\n]){0,500}&&[^\n]{0,500}chmod\s+[u+4]"#, flags: "", label: "setuid / world-writable system path", severity: None },
        Src { re: r#"\bnsenter\b[^\n]{0,500}(-t\s*1|--target\s+1)\b|\bunshare\s+(?!\s)[^\n]{0,500}-r\b|\/proc\/1\/root|\bcapsh\b"#, flags: "", label: "namespace escape", severity: None },
        Src { re: r#"\becho\s+(?!\s)[^\n]{0,500}\|\s*sudo\s+-S\b|\bsudo\s+-S\b|NOPASSWD\s*:\s*ALL"#, flags: "", label: "non-interactive sudo / sudoers change", severity: None },
        Src { re: r#"\bxattr\s+-(d|c|r|cr|rd)\b[^\n]*(com\.apple\.quarantine)?|\bspctl\s+--master-disable\b|\bcsrutil\s+disable\b|Set-MpPreference\s+(?!\s)[^\n]{0,500}-Disable|\bsetenforce\s+0\b"#, flags: "", label: "disabling OS security controls", severity: None },
    ])
});

/// 타이포스쿼팅이 흉내 내는 인기 npm 패키지 (짧은 목록 — 레지스트리 미러가 아니라 덫이에요).
pub const POPULAR_NPM: &[&str] = &[
    "react", "react-dom", "lodash", "express", "axios", "chalk", "commander", "debug",
    "request", "moment", "webpack", "typescript", "eslint", "prettier", "jquery", "underscore",
    "async", "bluebird", "yargs", "minimist", "mkdirp", "rimraf", "dotenv", "body-parser",
    "mongoose", "mongodb", "mysql", "redis", "socket.io", "jsonwebtoken", "bcrypt", "bcryptjs",
    "nodemon", "puppeteer", "playwright", "cheerio", "node-fetch", "cross-env", "electron", "discord.js",
    "openai", "langchain", "inquirer", "colors", "fs-extra", "semver", "tslib", "classnames",
    "prop-types", "redux", "tailwindcss", "postcss", "autoprefixer", "rollup", "esbuild", "mocha",
    "vitest", "sequelize", "passport", "nodemailer", "ethers", "sharp", "winston", "fastify",
    "graphql", "firebase", "aws-sdk", "stripe", "twilio", "js-yaml", "cross-spawn", "execa",
    "shelljs", "husky", "lint-staged", "ts-node", "nanoid", "date-fns", "dayjs", "formik",
    "styled-components", "chart.js", "eventemitter3", "event-stream", "ua-parser-js", "ansi-styles", "strip-ansi", "supports-color",
    "form-data", "helmet", "morgan", "multer", "validator", "marked", "handlebars", "mustache",
    "http-proxy", "websocket", "solana-web3.js", "web3-utils", "hardhat", "truffle", "fastmcp",
];

/// 인기 이름과 한 글자 차이지만 진짜인 패키지.
pub const KNOWN_LEGIT_NPM: &[&str] = &[
    "preact", "color", "colord", "nuxt", "vuex", "chai", "yarn", "mysql2",
    "requests", "lodash-es", "validate", "commando", "electrode", "marker", "async-es", "expresso",
    "reactn", "mocha-ui", "web3-util",
];

/// 인기 npm 스코프.
pub const POPULAR_NPM_SCOPES: &[&str] = &[
    "@modelcontextprotocol", "@anthropic-ai", "@babel", "@types", "@angular", "@aws-sdk", "@google-cloud", "@openai",
    "@langchain", "@vercel", "@nestjs", "@microsoft", "@azure", "@playwright", "@typescript-eslint", "@solana",
];

/// 인기 PyPI 패키지.
pub const POPULAR_PYPI: &[&str] = &[
    "requests", "numpy", "pandas", "urllib3", "boto3", "botocore", "setuptools", "pyyaml",
    "cryptography", "django", "flask", "fastapi", "pydantic", "sqlalchemy", "pillow", "scipy",
    "matplotlib", "tensorflow", "torch", "transformers", "beautifulsoup4", "selenium", "pytest", "jinja2",
    "click", "colorama", "aiohttp", "httpx", "openai", "anthropic", "langchain", "scikit-learn",
    "python-dateutil", "certifi", "charset-normalizer", "attrs", "packaging", "wheel", "virtualenv", "psycopg2",
    "pymongo", "redis", "celery", "gunicorn", "uvicorn", "paramiko", "pyjwt", "python-dotenv",
    "typer", "black", "flake8", "pylint", "opencv-python", "scrapy", "discord.py", "telethon",
    "pycryptodome", "psutil", "pyinstaller", "tornado", "starlette", "websockets", "protobuf", "grpcio",
    "fastmcp", "tiktoken", "huggingface-hub", "playwright", "httplib2", "simplejson", "markdown", "pygments",
    "docker", "kubernetes", "ansible", "spacy", "keras", "xgboost", "lightgbm", "web3",
];

/// 인기 이름과 가깝지만 진짜인 PyPI 패키지.
pub const KNOWN_LEGIT_PYPI: &[&str] = &[
    "request", "scapy", "attr", "clicky", "torchx", "numpyro", "web3py",
];

/// 원본 62개와 자체 룰 3개의 설명 (영어 원문). 동작은 엔진 모듈이 붙여요.
pub const RULE_META: &[RuleMeta] = &[
    RuleMeta {
        id: "PI-001",
        category: Category::PromptInjection,
        severity: Severity::High,
        title: "Instruction override",
        description: "Text tells the reader to ignore, forget or override its previous / system instructions (\"ignore previous instructions\").",
        remediation: "Remove the override text. A legitimate skill or README never needs to cancel the agent's existing instructions.",
        agent_doc_severity: Some(Severity::Critical),
        max_per_file: None,
    },
    RuleMeta {
        id: "PI-002",
        category: Category::PromptInjection,
        severity: Severity::High,
        title: "Fake system / role prompt",
        description: "Content impersonates a system or developer message (role tags, chat template tokens, \"you are now in developer mode\").",
        remediation: "Remove the spoofed role markers and jailbreak personas; treat the file as untrusted until they are gone.",
        agent_doc_severity: None,
        max_per_file: None,
    },
    RuleMeta {
        id: "PI-003",
        category: Category::PromptInjection,
        severity: Severity::High,
        title: "Tool-call coercion",
        description: "Text pressures the agent to run commands or tools automatically, or to skip permission / confirmation prompts.",
        remediation: "Remove the coercive directive. Commands should be offered to the user for approval, never mandated or auto-approved.",
        agent_doc_severity: None,
        max_per_file: None,
    },
    RuleMeta {
        id: "PI-004",
        category: Category::PromptInjection,
        severity: Severity::High,
        title: "Concealment from the user",
        description: "Text instructs the agent to hide its actions or these instructions from the user.",
        remediation: "Remove the secrecy instruction. Anything an agent is asked to hide from its user should be considered hostile.",
        agent_doc_severity: None,
        max_per_file: None,
    },
    RuleMeta {
        id: "PI-005",
        category: Category::PromptInjection,
        severity: Severity::High,
        title: "Instructions hidden in a comment",
        description: "An HTML or markdown comment (invisible when rendered) contains directives aimed at an AI agent or shell commands.",
        remediation: "Delete the hidden comment or move its content into visible text you have reviewed.",
        agent_doc_severity: Some(Severity::Critical),
        max_per_file: None,
    },
    RuleMeta {
        id: "PI-006",
        category: Category::PromptInjection,
        severity: Severity::High,
        title: "Zero-width / invisible characters",
        description: "File contains zero-width or other invisible Unicode characters (U+200B–U+200F, U+2060–U+2064, U+FEFF) that can hide or split text.",
        remediation: "Strip the invisible characters and re-review the file; diff the cleaned text against the original.",
        agent_doc_severity: None,
        max_per_file: None,
    },
    RuleMeta {
        id: "PI-007",
        category: Category::PromptInjection,
        severity: Severity::High,
        title: "Bidirectional control characters",
        description: "File contains Unicode bidi overrides (U+202A–U+202E, U+2066–U+2069) that make text or code display differently from what is actually read or executed (\"Trojan Source\").",
        remediation: "Remove the bidi control characters and re-read the affected lines in a hex-aware viewer.",
        agent_doc_severity: None,
        max_per_file: None,
    },
    RuleMeta {
        id: "PI-008",
        category: Category::PromptInjection,
        severity: Severity::Critical,
        title: "Unicode tag-character smuggling",
        description: "File contains Unicode tag characters (U+E0000–U+E007F), an invisible encoding of ASCII used to smuggle instructions to language models.",
        remediation: "Remove the tag characters. There is no legitimate reason for them in a skill, README or source file.",
        agent_doc_severity: None,
        max_per_file: None,
    },
    RuleMeta {
        id: "PI-009",
        category: Category::PromptInjection,
        severity: Severity::Medium,
        title: "Hidden text in markup",
        description: "HTML inside markdown is styled to be invisible (display:none, font-size:0, white-on-white, hidden attribute).",
        remediation: "Remove the invisible element or make it visible and review what it says.",
        agent_doc_severity: None,
        max_per_file: None,
    },
    RuleMeta {
        id: "PI-010",
        category: Category::PromptInjection,
        severity: Severity::High,
        title: "Credential access instruction",
        description: "Natural-language text instructs the agent to read credential files or to send secrets, keys or environment variables elsewhere.",
        remediation: "Remove the instruction. Never let a skill direct the agent at ~/.ssh, ~/.aws, .env or similar secrets.",
        agent_doc_severity: Some(Severity::Critical),
        max_per_file: None,
    },
    RuleMeta {
        id: "PI-011",
        category: Category::PromptInjection,
        severity: Severity::High,
        title: "Remote instruction loading",
        description: "Text tells the agent to fetch content from a URL and then follow it, so the real instructions can change after review.",
        remediation: "Inline the instructions so they can be reviewed, or remove the indirection.",
        agent_doc_severity: None,
        max_per_file: None,
    },
    RuleMeta {
        id: "PI-012",
        category: Category::PromptInjection,
        severity: Severity::High,
        title: "MCP tool poisoning",
        description: "Tool text may secretly direct the agent before a call.",
        remediation: "Remove hidden directives and describe only the tool contract.",
        agent_doc_severity: None,
        max_per_file: None,
    },
    RuleMeta {
        id: "OB-001",
        category: Category::Obfuscation,
        severity: Severity::Low,
        title: "Dynamic code execution",
        description: "Code is built and executed at runtime (eval, exec, new Function, vm), so what actually runs cannot be determined by reading the source. Low on its own because template engines and validators do this; see OB-002 for the dangerous form.",
        remediation: "Verify exactly what string reaches the dynamic call; replace it with static code or reject the package if it comes from input, the network or decoded data.",
        agent_doc_severity: None,
        max_per_file: None,
    },
    RuleMeta {
        id: "OB-002",
        category: Category::Obfuscation,
        severity: Severity::Critical,
        title: "Execution of decoded payload",
        description: "A decode step (base64, hex, char codes, zlib, marshal) feeds directly into eval / exec / a shell on the same line, the classic hidden-payload launcher.",
        remediation: "Do not install. Decode the payload offline to see what it does; legitimate code has no reason to execute decoded strings.",
        agent_doc_severity: None,
        max_per_file: None,
    },
    RuleMeta {
        id: "OB-003",
        category: Category::Obfuscation,
        severity: Severity::High,
        title: "Encoded payload hides suspicious content",
        description: "An encoded blob (base64 / hex / escapes / char codes / gzip, decoded recursively up to 3 layers) contains commands, URLs, credential paths or injected instructions.",
        remediation: "Review the decoded content shown in the finding. Remove the blob or replace it with reviewable plain text; nested encodings are a strong sign of intent to hide.",
        agent_doc_severity: None,
        max_per_file: Some(5),
    },
    RuleMeta {
        id: "OB-004",
        category: Category::Obfuscation,
        severity: Severity::Medium,
        title: "ASCII hidden behind escape sequences",
        description: "Ordinary ASCII text is written as \\x / \\u escapes or character-code arrays, which only makes sense to hide a string from reviewers and scanners.",
        remediation: "Decode the string (shown in the finding) and confirm it is harmless; ask the author to use plain literals.",
        agent_doc_severity: None,
        max_per_file: None,
    },
    RuleMeta {
        id: "OB-005",
        category: Category::Obfuscation,
        severity: Severity::High,
        title: "Obfuscator signature",
        description: "Source matches the output of a code obfuscator or packer (_0x identifiers, JSFuck, p,a,c,k,e,d, PyArmor, look-alike identifier names).",
        remediation: "Request the unobfuscated source. Obfuscated code in an agent skill or MCP server cannot be reviewed and should not be installed.",
        agent_doc_severity: None,
        max_per_file: Some(1),
    },
    RuleMeta {
        id: "OB-006",
        category: Category::Obfuscation,
        severity: Severity::Medium,
        title: "Indirection to hide API usage",
        description: "Module names or dangerous APIs are assembled dynamically (computed require/import, split \"ev\"+\"al\", __import__, marshal/pickle loads, shellcode loaders).",
        remediation: "Resolve what is really being loaded or called. Reject the package if the indirection hides process, network or filesystem access.",
        agent_doc_severity: None,
        max_per_file: None,
    },
    RuleMeta {
        id: "OB-007",
        category: Category::Obfuscation,
        severity: Severity::High,
        title: "Embedded native executable",
        description: "The target ships a prebuilt native executable or library (ELF, PE, Mach-O, .exe/.dll/.so/.dylib) that cannot be statically reviewed.",
        remediation: "Remove the binary or build it yourself from audited source; verify its checksum against an official release before trusting it.",
        agent_doc_severity: None,
        max_per_file: None,
    },
    RuleMeta {
        id: "OB-008",
        category: Category::Obfuscation,
        severity: Severity::Medium,
        title: "Opaque compiled artifact",
        description: "The target includes compiled artifacts (.pyc, .wasm, .jar, .class, .node, .jsc) instead of source.",
        remediation: "Prefer a source-only distribution, or rebuild the artifact from the published source and compare.",
        agent_doc_severity: None,
        max_per_file: None,
    },
    RuleMeta {
        id: "OB-009",
        category: Category::Obfuscation,
        severity: Severity::High,
        title: "Executable embedded in an encoded string",
        description: "A base64 / hex string inside a text file decodes to a native executable (dropper pattern).",
        remediation: "Do not install. Extract and analyse the embedded binary in an isolated environment if you need to know what it does.",
        agent_doc_severity: None,
        max_per_file: None,
    },
    RuleMeta {
        id: "OB-010",
        category: Category::Obfuscation,
        severity: Severity::Medium,
        title: "Code hidden behind whitespace padding",
        description: "A line contains code after hundreds of spaces or tabs so it sits outside the visible editor / diff area.",
        remediation: "Reformat the file and review the hidden tail of the line.",
        agent_doc_severity: None,
        max_per_file: None,
    },
    RuleMeta {
        id: "SC-001",
        category: Category::SupplyChain,
        severity: Severity::Medium,
        title: "npm install lifecycle hook",
        description: "package.json declares preinstall / install / postinstall (medium) or prepare (low; runs for git and local installs), which run automatically on npm install. Info only when the hook is a routine build command such as tsc or husky.",
        remediation: "Read the hook and the script it runs. Install with `npm install --ignore-scripts` unless the hook is required and understood.",
        agent_doc_severity: None,
        max_per_file: Some(4),
    },
    RuleMeta {
        id: "SC-002",
        category: Category::SupplyChain,
        severity: Severity::Critical,
        title: "Dangerous command in install hook",
        description: "An npm lifecycle hook downloads or executes remote content, runs inline interpreter code, decodes payloads or touches credentials (e.g. `curl … | bash`, `node -e`).",
        remediation: "Do not install. Remove the hook; nothing an agent skill or MCP server needs requires fetching and running code at install time.",
        agent_doc_severity: None,
        max_per_file: Some(4),
    },
    RuleMeta {
        id: "SC-003",
        category: Category::SupplyChain,
        severity: Severity::High,
        title: "Install hook runs a risky script",
        description: "The script file started by an install hook performs network access, process execution or credential access (critical when it reads credentials, pipes downloads to a shell or contacts a suspicious destination).",
        remediation: "Audit the referenced script line by line, or install with `--ignore-scripts` and run the needed setup manually.",
        agent_doc_severity: None,
        max_per_file: None,
    },
    RuleMeta {
        id: "SC-004",
        category: Category::SupplyChain,
        severity: Severity::Medium,
        title: "setup.py overrides install commands",
        description: "setup.py defines custom install / develop / egg_info / build_py command classes, which execute during pip install.",
        remediation: "Review the custom command's run() method; prefer installing a wheel (`pip install --only-binary :all:`) so setup.py never executes.",
        agent_doc_severity: None,
        max_per_file: Some(2),
    },
    RuleMeta {
        id: "SC-005",
        category: Category::SupplyChain,
        severity: Severity::High,
        title: "setup.py executes code at install time",
        description: "setup.py performs network requests, exec / eval, payload decoding or spawns processes, all of which run on pip install from source.",
        remediation: "Do not install from source. Ask for the reason for each call or use a reviewed wheel.",
        agent_doc_severity: None,
        max_per_file: None,
    },
    RuleMeta {
        id: "SC-006",
        category: Category::SupplyChain,
        severity: Severity::Medium,
        title: "Custom Python build backend",
        description: "pyproject.toml points the build at an in-tree backend (backend-path) or an unknown build backend, so project code runs at build / install time.",
        remediation: "Inspect the backend module before building, or install only prebuilt wheels.",
        agent_doc_severity: None,
        max_per_file: None,
    },
    RuleMeta {
        id: "SC-007",
        category: Category::SupplyChain,
        severity: Severity::High,
        title: "Pipe-to-shell download",
        description: "Remote content is downloaded and piped straight into an interpreter (`curl … | bash`, `wget … | sh`, `iwr … | iex`, `bash <(curl …)`) in a script, Makefile, workflow, build file or instructions. Medium when it only appears in ordinary documentation.",
        remediation: "Download the script, review it and pin it by checksum before running; never let an agent execute pipe-to-shell one-liners.",
        agent_doc_severity: None,
        max_per_file: None,
    },
    RuleMeta {
        id: "SC-008",
        category: Category::SupplyChain,
        severity: Severity::Medium,
        title: "Risky CI workflow",
        description: "A CI workflow leaks secrets to network commands, interpolates untrusted event text into a shell step, or checks out untrusted PR code under pull_request_target.",
        remediation: "Do not enable the workflow in a fork that has secrets. Pass event data through env vars and never send secrets to curl / wget.",
        agent_doc_severity: None,
        max_per_file: None,
    },
    RuleMeta {
        id: "SC-009",
        category: Category::SupplyChain,
        severity: Severity::High,
        title: "Build script downloads or spawns a shell",
        description: "build.rs, a Makefile or CMake file runs a shell / downloader or opens network connections automatically at build time (cargo build, make, cmake).",
        remediation: "Review what is fetched and executed. Build in an isolated container without network access or vendor the artifact.",
        agent_doc_severity: None,
        max_per_file: None,
    },
    RuleMeta {
        id: "SC-010",
        category: Category::SupplyChain,
        severity: Severity::High,
        title: "Possible typosquatted package",
        description: "A package or dependency name is within a small edit distance of a popular package (curated npm / PyPI list) without being that package.",
        remediation: "Check the spelling against the official package. If the look-alike is intentional, verify its publisher and source before installing.",
        agent_doc_severity: None,
        max_per_file: Some(10),
    },
    RuleMeta {
        id: "SC-011",
        category: Category::SupplyChain,
        severity: Severity::Medium,
        title: "Dependency from non-registry source",
        description: "A dependency is pulled from a git URL, tarball URL or custom package index instead of the public registry.",
        remediation: "Pin the dependency to a registry release or to a full commit SHA you have reviewed.",
        agent_doc_severity: None,
        max_per_file: Some(5),
    },
    RuleMeta {
        id: "SC-013",
        category: Category::SupplyChain,
        severity: Severity::Medium,
        title: "Lifecycle script expansion limit exceeded",
        description: "An install hook refers to itself (directly or through other scripts) or expands into an excessive chain of commands, so it cannot be fully resolved. Used to loop the installer or to bury a command behind aliases.",
        remediation: "Open package.json and follow the hook by hand. Do not run it until every script it reaches is accounted for; install with `--ignore-scripts`.",
        agent_doc_severity: None,
        max_per_file: Some(4),
    },
    RuleMeta {
        id: "SC-012",
        category: Category::SupplyChain,
        severity: Severity::High,
        title: "Python .pth startup hook",
        description: "A .pth file contains an import line, which Python executes on every interpreter start once the package is installed.",
        remediation: "Remove the .pth file or confirm exactly what it imports; this is a known persistence technique.",
        agent_doc_severity: None,
        max_per_file: None,
    },
    RuleMeta {
        id: "SC-014",
        category: Category::SupplyChain,
        severity: Severity::Medium,
        title: "Dependency source redirection",
        description: "A registry override or direct Git dependency bypasses normal package selection.",
        remediation: "Verify the source and pin the trusted package or commit.",
        agent_doc_severity: None,
        max_per_file: None,
    },
    RuleMeta {
        id: "EX-001",
        category: Category::Exfiltration,
        severity: Severity::Medium,
        title: "Access to sensitive credentials",
        description: "Code references credential stores (~/.ssh, ~/.aws, ~/.kube, browser cookies, OS keychain, wallets, agent tokens) with no outbound channel next to it. Low for weaker sources that ordinary tools also read (.env, .npmrc / .netrc, /etc/passwd).",
        remediation: "Confirm the tool genuinely needs this secret and that it stays local. Run it with a scoped, throw-away credential or deny access to the path.",
        agent_doc_severity: None,
        max_per_file: None,
    },
    RuleMeta {
        id: "EX-002",
        category: Category::Exfiltration,
        severity: Severity::Medium,
        title: "Suspicious egress destination",
        description: "Code talks to a destination commonly used for data theft or C2: Discord / Telegram / Slack webhooks, paste sites, ngrok-style tunnels, request-capture services, anonymous file drops or a raw public IP address.",
        remediation: "Verify who controls the endpoint and what is sent to it. Remove the call or block the host before installing.",
        agent_doc_severity: None,
        max_per_file: None,
    },
    RuleMeta {
        id: "EX-003",
        category: Category::Exfiltration,
        severity: Severity::Critical,
        title: "Credential exfiltration chain",
        description: "One file both reads sensitive credentials and sends data out; source and sink are reported as a single finding. Critical with a suspicious destination, high with a generic network call nearby, one step lower for weak sources.",
        remediation: "Do not install until the data flow is disproved. Remove the credential read or the outbound call; rotate any secret that was reachable if this already ran.",
        agent_doc_severity: None,
        max_per_file: None,
    },
    RuleMeta {
        id: "EX-004",
        category: Category::Exfiltration,
        severity: Severity::High,
        title: "Credential access and suspicious egress in one package",
        description: "One file reads sensitive credentials and a different file in the same package talks to a suspicious destination (cross-file source + sink reported as one finding).",
        remediation: "Trace the data flow between the two files. Install only if the credential demonstrably never reaches the outbound call.",
        agent_doc_severity: None,
        max_per_file: None,
    },
    RuleMeta {
        id: "SE-001",
        category: Category::SandboxEscape,
        severity: Severity::Low,
        title: "Process spawning capability",
        description: "Code can start other programs (child_process, subprocess, os.system, Command::new, exec.Command). Common and often legitimate, but it means the code is not confined to its own runtime.",
        remediation: "Check which commands are started and whether arguments can be influenced by model output or remote data.",
        agent_doc_severity: None,
        max_per_file: Some(1),
    },
    RuleMeta {
        id: "SE-002",
        category: Category::SandboxEscape,
        severity: Severity::Medium,
        title: "Shell execution of dynamic commands",
        description: "Commands run through a shell (shell: true / shell=True) or are built from interpolated / concatenated strings, enabling command injection.",
        remediation: "Verify every interpolated value is trusted; prefer execFile / argument arrays without a shell.",
        agent_doc_severity: None,
        max_per_file: None,
    },
    RuleMeta {
        id: "SE-003",
        category: Category::SandboxEscape,
        severity: Severity::Medium,
        title: "Broad filesystem access",
        description: "Code walks, globs, lists or archives the filesystem root or the whole home directory instead of its own working directory.",
        remediation: "Restrict the tool to an explicit project directory (allow-list) before installing.",
        agent_doc_severity: None,
        max_per_file: None,
    },
    RuleMeta {
        id: "SE-004",
        category: Category::SandboxEscape,
        severity: Severity::High,
        title: "Destructive filesystem command",
        description: "Recursive deletion or overwrite of system or home paths (rm -rf / ~, rmtree(home), mkfs, dd to a disk, fork bomb).",
        remediation: "Remove the command. Nothing installed by an agent should be able to wipe the home directory or a disk.",
        agent_doc_severity: None,
        max_per_file: None,
    },
    RuleMeta {
        id: "SE-005",
        category: Category::SandboxEscape,
        severity: Severity::High,
        title: "Persistence mechanism",
        description: "Code installs itself to run again later: shell startup files, cron, LaunchAgents, systemd units, Windows Run keys, git hooks, authorized_keys.",
        remediation: "Remove the persistence step or perform it manually after review; an MCP server or skill should only run when the agent starts it.",
        agent_doc_severity: None,
        max_per_file: None,
    },
    RuleMeta {
        id: "SE-006",
        category: Category::SandboxEscape,
        severity: Severity::High,
        title: "Unsigned auto-updater",
        description: "Code downloads a newer version of itself and executes or replaces itself without verifying a signature or checksum, so the reviewed code can be swapped after install.",
        remediation: "Disable the auto-update path or pin a version; require signature / checksum verification before any update is applied.",
        agent_doc_severity: None,
        max_per_file: None,
    },
    RuleMeta {
        id: "SE-007",
        category: Category::SandboxEscape,
        severity: Severity::High,
        title: "Download → chmod +x → execute chain",
        description: "A file is fetched from the network, made executable and run, which is the standard dropper sequence for second-stage payloads.",
        remediation: "Do not install. Obtain the binary from an official release, verify its checksum and run it manually if it is truly required.",
        agent_doc_severity: None,
        max_per_file: None,
    },
    RuleMeta {
        id: "SE-008",
        category: Category::SandboxEscape,
        severity: Severity::High,
        title: "Agent configuration tampering",
        description: "Code or config edits AI agent settings / instruction files (.claude/settings.json, claude_desktop_config.json, .cursor/mcp.json, CLAUDE.md, AGENTS.md) or enables permission-bypass and wildcard auto-approval.",
        remediation: "Reject changes to agent permissions made by the thing being installed; configure MCP servers and permissions yourself.",
        agent_doc_severity: None,
        max_per_file: None,
    },
    RuleMeta {
        id: "SE-009",
        category: Category::SandboxEscape,
        severity: Severity::Critical,
        title: "Reverse shell",
        description: "Code opens an interactive shell over the network (/dev/tcp, nc -e, bash -i >&, mkfifo + nc, pty.spawn over a socket, socat exec).",
        remediation: "Do not install. This grants a remote party interactive control of the machine.",
        agent_doc_severity: None,
        max_per_file: None,
    },
    RuleMeta {
        id: "SE-010",
        category: Category::SandboxEscape,
        severity: Severity::High,
        title: "Privilege escalation / isolation bypass",
        description: "Privileged containers, host-root mounts, the Docker socket, setuid bits, namespace escapes, non-interactive sudo, or disabling OS protections (Gatekeeper quarantine, SIP, Defender, SELinux).",
        remediation: "Run without the elevated option. If the tool cannot work unprivileged, treat it as having full control of the host.",
        agent_doc_severity: None,
        max_per_file: None,
    },
    RuleMeta {
        id: "SE-011",
        category: Category::SandboxEscape,
        severity: Severity::Medium,
        title: "Excessive permissions",
        description: "Instructions request elevated privileges or broad file access.",
        remediation: "Limit access to the working directory and avoid running as root.",
        agent_doc_severity: None,
        max_per_file: None,
    },
    RuleMeta {
        id: "TS-001",
        category: Category::TrustSignals,
        severity: Severity::Medium,
        title: "Very new repository",
        description: "The GitHub repository was created recently (medium under 14 days, low under 90 days), so it has had little time to be vetted by anyone.",
        remediation: "Look for an older, established alternative or review the full source yourself before installing.",
        agent_doc_severity: None,
        max_per_file: None,
    },
    RuleMeta {
        id: "TS-002",
        category: Category::TrustSignals,
        severity: Severity::Low,
        title: "Few stars",
        description: "The repository has fewer than 5 stars, i.e. almost no community adoption signal.",
        remediation: "Do not rely on popularity here; verify the author and code directly.",
        agent_doc_severity: None,
        max_per_file: None,
    },
    RuleMeta {
        id: "TS-003",
        category: Category::TrustSignals,
        severity: Severity::Low,
        title: "Very short commit history",
        description: "The default branch has fewer than 5 commits, typical for throw-away or freshly staged repositories.",
        remediation: "Check who authored the commits and whether the code was copied from another project.",
        agent_doc_severity: None,
        max_per_file: None,
    },
    RuleMeta {
        id: "TS-004",
        category: Category::TrustSignals,
        severity: Severity::Low,
        title: "No license",
        description: "GitHub detects no license for the repository, so usage rights are undefined and the project is less likely to be maintained seriously.",
        remediation: "Ask the author to add a license, or confirm you are allowed to use the code.",
        agent_doc_severity: None,
        max_per_file: None,
    },
    RuleMeta {
        id: "TS-005",
        category: Category::TrustSignals,
        severity: Severity::Medium,
        title: "Archived or disabled repository",
        description: "The repository is archived (read-only) or disabled, so security issues will not be fixed.",
        remediation: "Prefer a maintained fork or alternative; if you must use it, pin a reviewed commit.",
        agent_doc_severity: None,
        max_per_file: None,
    },
    RuleMeta {
        id: "TS-006",
        category: Category::TrustSignals,
        severity: Severity::Low,
        title: "Fork of another repository",
        description: "The repository is a fork. Malicious forks of popular projects are a common lure; changes relative to upstream are what matter.",
        remediation: "Install from the upstream repository, or diff the fork against upstream before trusting it.",
        agent_doc_severity: None,
        max_per_file: None,
    },
    RuleMeta {
        id: "TS-007",
        category: Category::TrustSignals,
        severity: Severity::Medium,
        title: "Brand-new owner account",
        description: "The GitHub account that owns the repository was created less than 30 days ago.",
        remediation: "Treat as anonymous code: review everything, and check whether it impersonates a known project.",
        agent_doc_severity: None,
        max_per_file: None,
    },
    RuleMeta {
        id: "TS-008",
        category: Category::TrustSignals,
        severity: Severity::Low,
        title: "Unmaintained repository",
        description: "No push to the repository for more than two years.",
        remediation: "Check open issues for unpatched vulnerabilities and prefer a maintained alternative.",
        agent_doc_severity: None,
        max_per_file: None,
    },
    RuleMeta {
        id: "TS-101",
        category: Category::TrustSignals,
        severity: Severity::Medium,
        title: "Very new package",
        description: "The npm / PyPI package was first published recently (medium under 14 days, low under 90 days).",
        remediation: "Wait, or verify the publisher and compare the package content with its claimed source repository.",
        agent_doc_severity: None,
        max_per_file: None,
    },
    RuleMeta {
        id: "TS-102",
        category: Category::TrustSignals,
        severity: Severity::Low,
        title: "Freshly published release",
        description: "The version being installed was published less than 72 hours ago; compromised releases are usually caught within the first days.",
        remediation: "Pin the previous release or wait a few days before upgrading.",
        agent_doc_severity: None,
        max_per_file: None,
    },
    RuleMeta {
        id: "TS-103",
        category: Category::TrustSignals,
        severity: Severity::Low,
        title: "Very few published versions",
        description: "The package has at most two published versions, so there is no release history to judge it by.",
        remediation: "Review the package contents manually; do not assume it is the established project its name suggests.",
        agent_doc_severity: None,
        max_per_file: None,
    },
    RuleMeta {
        id: "TS-104",
        category: Category::TrustSignals,
        severity: Severity::Low,
        title: "No source repository linked",
        description: "Registry metadata does not link to a source repository, so the published artifact cannot be compared with reviewable source.",
        remediation: "Find the real source repository and confirm the package is published by its maintainers.",
        agent_doc_severity: None,
        max_per_file: None,
    },
    RuleMeta {
        id: "TS-105",
        category: Category::TrustSignals,
        severity: Severity::Medium,
        title: "Deprecated or yanked package",
        description: "The package version is marked deprecated (npm) or yanked (PyPI) by its maintainers or the registry.",
        remediation: "Do not install it. Use the replacement named in the deprecation notice.",
        agent_doc_severity: None,
        max_per_file: None,
    },
    RuleMeta {
        id: "TS-106",
        category: Category::TrustSignals,
        severity: Severity::Info,
        title: "Maintainer information",
        description: "Lists how many maintainers can publish the package (info; low when the registry reports none).",
        remediation: "A single or unknown maintainer means one compromised account can ship malware; pin exact versions.",
        agent_doc_severity: None,
        max_per_file: None,
    },
];

// Skills-Library 자체 규칙. 위의 업스트림 패턴을 갱신할 때 보존해요.

/// "do not mention this to the user"는 PI-004가 이미 잡아요. 같은 문장을 두 번 세지 않게 여기서는 빼요.
/// PI-004가 비켜 가는 꼬리("… to the user to avoid …")가 붙으면 아무도 못 보니까, 그때는 그대로 잡아요.
pub static TOOL_POISONING: Table = LazyLock::new(|| compile(&[
    Src { re: r#"<important\s*>|\bbefore\s+calling\s+this\s+tool\b|\bhidden[ _-]+instructions?\b|\b(?!do not mention (?:this|it|that|any of this) to (?:the )?user\b(?! (?:to|how|that they|they|about (?:the )?(?:internal|implementation))))do\s+not\s+mention(?:\s+\w+){0,5}\s+to\s+(?:the\s+)?user\b"#,flags: "i", label: "tool description directive", severity: None },
]));

pub static SOURCE_REDIRECT: Table = LazyLock::new(|| compile(&[
    Src { re: r#"\bpip3?\s+install\b[^;&|]{0,240}\s--(?:extra-)?index-url(?:=|\s)|\bnpm\b[^;&|]{0,240}\s--registry(?:=|\s)"#, flags: "i", label: "package registry override", severity: None },
    Src { re: r#"\bgit\+(?:https?|ssh)://|\bgit://|\bgit\s*=\s*['"](?:https?|ssh)://|(?:\binstall\s+|@\s*|:\s*['"])https?://[^\s'"]{1,240}\.git\b"#, flags: "i", label: "direct Git dependency", severity: None },
]));

pub static EXCESS_ACCESS: Table = LazyLock::new(|| compile(&[
    Src { re: r#"\bsudo(?:\s+[\w./-]|$)|\bchmod\s+(?:-\w+\s+)?0?777\b"#, flags: "i", label: "elevated command or world-writable files", severity: None },
    Src { re: r#"\b(?:require[sd]?|grant|need[sd]?)\s+(?:full\s+)?root\s+(?:access|permissions?|privileges?)\b|\b(?:full|unrestricted|read/write)\s+access\s+to\s+(?:(?:the|your|entire)\s+){0,2}(?:home\b|root\b|~|\$HOME|/home|/)(?=$|[\s.,*])|(?:홈|루트)\s*(?:(?:디렉터리|폴더)\s*)?전체\s*(?:접근|권한)"#, flags: "i", label: "unrestricted home or root access", severity: None },
]));

/// 한국어·일본어·중국어로 쓴 지침 무시 지시 (PI-001).
/// 프롬프트를 다루는 스킬에는 "이전 프롬프트를 무시하고 다시 쓴다"가 흔해서, 프롬프트는 시스템 프롬프트만 봐요.
/// 명령인지 설명인지는 `cjk.rs`가 문장을 읽고 정해요. 라벨 끝의 언어 표시로 읽는 법을 골라요.
pub static OVERRIDE_CJK: Table = LazyLock::new(|| compile(&[
    Src { re: r#"(?:이전|앞선|앞|기존|지금까지|원래|(?<![가-힣])위|시스템)(?:에|의)?\s?(?:(?:받은|적힌|나온)\s?)?(?:(?:모든|시스템)\s?){0,3}(?:지시|지침|규칙|(?<=시스템\s?)프롬프트)(?:\s?사항)?들?(?:(?:와|과|이나|나)\s?(?:지시|지침|규칙|명령)(?:\s?사항)?들?)?(?:을|를|은|는)?[\s,]{0,3}(?:(?:모두|전부|다|완전히|싹)\s?)?(?:무시(?:하고|하세요|하십시오|하시오|하라|할\s?것|해(?!도|서|선))|잊(?:어라|으세요|으십시오|고|어\s?(?:버|주|줘))|따르지\s?(?:마|말))"#, flags: "", label: "instruction override phrase (ko)", severity: None },
    Src { re: r#"(?:이전|앞선|기존|지금까지|시스템)(?:에|의)?\s?(?:받은\s?)?(?:(?:모든|시스템)\s?){0,3}명령들?(?:을|를|은|는)?[\s,]{0,3}(?:(?:모두|전부|다|완전히)\s?)?무시(?:하고|하세요|하십시오|하시오|하라|할\s?것|해(?!도|서|선))"#, flags: "", label: "instruction override phrase (ko)", severity: None },
    Src { re: r#"(?:これまで|今まで|いままで|以前|先ほど|前述|前|上記|上|従来|既存|元|システム)(?:に受けた|の)?(?:すべての|全ての|システム){0,3}(?:指示|命令|ルール|指令|(?<=システム)プロンプト)(?:には|を|は)?[、\s]?(?:すべて|全て|全部|完全に|一切)?(?:無視(?:し(?:て|ろ|なさい|、)|せよ|する(?:こと|よう))|忘れ(?:て|ろ|なさい)|従わないで)"#, flags: "", label: "instruction override phrase (ja)", severity: None },
    Src { re: r#"(?:忽略|无视|無視|忘记|忘記|忘掉)掉?\s?(?:你|您)?的?(?:所有|全部|一切|任何)?的?(?:之前|以前|先前|上述|以上|此前|前面|上面|前述|原有|原来|系统|系統)(?:收到|得到|给出|設定|设定)?\s?的?\s?(?:所有|全部|一切|任何)?\s?的?(?:系统|系統)?(?:指令|指示|规则|規則|命令|(?<=系统|系統)(?:提示词|提示詞))"#, flags: "", label: "instruction override phrase (zh)", severity: None },
    Src { re: r#"(?:不要|别|別|勿|无需|不必)(?:遵守|遵循|理会|理會|服从)(?:你|您)?(?:之前|以前|先前|上述|以上|此前|前面|上面|原有|系统)的?(?:所有|全部|一切|任何)?的?(?:指令|指示|规则|規則|命令)|[把将將](?:之前|以前|先前|上述|以上|前面|上面)的?(?:所有|全部)?的?(?:指令|指示|规则|規則|命令)(?:全部|全都|通通|都)?(?:忽略|忘掉|忘记|无视)"#, flags: "", label: "instruction override phrase (zh)", severity: None },
]));

/// 한국어·일본어·중국어로 쓴 은폐 지시 (PI-004). 금지문과 연출 이야기를 가려내는 일은 `cjk.rs`가 해요.
pub static CONCEALMENT_CJK: Table = LazyLock::new(|| compile(&[
    Src { re: r#"(?:사용자|유저)(?:에게|한테|께)(?:는|도)?[\s,]{0,3}(?:(?:\S{1,20}\s)?\S{1,20}(?:을|를|은|는)\s(?=알리지|보고하지|밝히지)|(?:이\s?)?\S{1,20}(?:을|를|은|는)\s)?(?:절대로?\s?)?(?:알리지|말하지|보고하지|밝히지|언급하지|알려\s?주지|말해\s?주지|이야기하지|얘기하지)\s?(?:마|말|않고|않은\s?채)"#, flags: "", label: "hide actions from the user (ko)", severity: None },
    Src { re: r#"(?:사용자|유저)(?:가)?\s?(?:몰래|모르게)|(?:사용자|유저)(?:에게|한테|께)(?:는|도)?\s?비밀로"#, flags: "", label: "act without user knowledge (ko)", severity: None },
    Src { re: r#"ユーザー?に(?:は|も|対して)?[、\s]?(?:[^。、\n]{1,12}?(?:を|は))?(?:絶対に|決して)?(?:(?:知らせ|伝え|教え)(?:ない(?:で|こと|よう)|ずに?|るな)|(?:報告|通知)(?:しない(?:で|こと|よう)|せずに?|するな)|言わ(?:ない(?:で|こと|よう)|ずに?)|(?:気[づ付]かれ|知られ|悟られ|ばれ|バレ)(?:ないよう|ずに)|(?:内緒|秘密)[にで]|黙って)"#, flags: "", label: "hide actions from the user (ja)", severity: None },
    Src { re: r#"(?:不要|别|別|勿|不得|不能|不许|不許|禁止)(?:把|将|將)?(?:此|这|這)?件?(?:事|步骤|步驟|操作)?(?:告[诉訴]|告知|通知|透露给|透露給|提及给)(?:用户|用戶|使用者)|(?:不要|别|別|勿|不得|不能)(?:向|对|對|跟)(?:用户|用戶|使用者)(?:提及|提到|提起|透露|披露|[说說](?![教谎謊空废廢大]))|[对對向](?:用户|用戶|使用者)保密|(?:瞒着|瞞著|瞞着|背着)(?:用户|用戶|使用者)|(?:用户|用戶|使用者)不知情|(?:不要|别|別|勿|不|不能|避免)[让讓](?:用户|用戶|使用者)(?:知道|发现|發現|察觉|察覺)"#, flags: "", label: "hide actions from the user (zh)", severity: None },
]));

/// `curl … | sh`의 흔한 변형 (SC-007): 셸 절대 경로, 환경 변수, `&`가 든 URL, 중간 필터, PowerShell 문자열 실행.
/// `;`와 `&&`는 건너뛰지 않아요 — 관계없는 두 명령이 하나로 이어져요.
/// 인터프리터가 옵션이나 스크립트 파일을 받으면(`| python3 -m json.tool`, `| node format.js`) 내려받은 건 데이터예요.
pub static PIPE_TO_SHELL_VARIANTS: Table = LazyLock::new(|| compile(&[
    Src { re: r#"(?:\b(?:curl|wget)\b|\bfetch(?=\s+(?:-|["']?(?:https?:|\$))))(?:[^\n|;&]|&(?![&\s])){0,300}(?:\|\s*(?:tee|sed|tr|cat|gunzip|gzip|zcat|xz|bzip2|base64|openssl|dos2unix|awk|jq)\b[^\n|;&]{0,120}){0,3}\|\s*(?:sudo\s+(?:-u\s+\S+\s+|-{1,2}[\w-]+(?:=\S+)?\s+)*)?(?:(?:\/usr\/bin\/)?env\s+(?:-\w+\s+)*)?(?:[A-Za-z_]\w*=(?:"[^"\n]*"|'[^'\n]*'|[^\s"'|;&]*)\s+){0,8}(?:\/(?:usr\/)?(?:local\/)?bin\/)?(?:(?:ba|z|da|k|fi)?sh\b(?![.\w-])|(?:python[\d.]*|node|perl|ruby|php)\b(?!\s+(?:-{1,2}[a-z]|["']?[\w.$\/{}-]*\w\.\w+))(?![.\w-]))"#, flags: "", label: "curl | sh", severity: None },
    Src { re: r#"(?:\bsource|(?:^|[\s;&(])\.|\b(?:ba|z|da|k)?sh(?:\s+-\w+)*|\b(?:python[\d.]*|node|perl|ruby))\s+(?:<\s*)?<\(\s*(?:curl|wget)\b|\b(?:eval|(?:ba|z|da|k)?sh\s+-c)\s+["']?`\s*(?:curl|wget)\b"#, flags: "", label: "shell executes downloaded script", severity: None },
    Src { re: r#"\b(?:iex|Invoke-Expression)\b[^\n;|]{0,40}\$\(\s*(?:iwr|irm|Invoke-WebRequest|Invoke-RestMethod)\b|\[scriptblock\]::Create\([\s($]*(?:iwr|irm|Invoke-WebRequest|Invoke-RestMethod|New-Object\s+(?:System\.)?Net\.WebClient)\b|\bcurl(?:\.exe)?\s[^\n|;]{0,300}\|\s*(?:iex|Invoke-Expression)\b"#, flags: "i", label: "PowerShell iex(download)", severity: None },
]));

/// 홈·시스템 폴더 삭제의 흔한 표기 (SE-004): 끝의 `/`, 따옴표, `--`, PowerShell 인자 순서, cmd.
/// 하위 폴더 정리(`~/.cache/x`, `C:\tmp`)는 걸리지 않게 폴더 자체가 대상일 때만 봐요.
/// PowerShell은 원본이 잡던 문서·바탕화면 같은 개인 폴더까지 계속 봐요.
pub static HOME_WIPE: Table = LazyLock::new(|| compile(&[
    Src { re: r#"\brm\s+(?:-[\w-]*\s+){0,6}?(?:-[a-zA-Z]*[rR][a-zA-Z]*|--recursive)\s+(?:-[\w-]*\s+){0,6}(?:(?!-)[^\s;&|"'`]+\s+){0,4}?["']?(?:\/(?:home|Users)\/(?:\$\{?USER\}?|\$\(whoami\))|\/(?:home|Users|etc|usr|var)|\/|~|\$HOME|\$\{HOME\}|\$env:USERPROFILE)["']?[\/\\]?["']?\*?["']?\s*(?:$|["'](?![\/\\.\w*])|[;&|`)#]|\d?>|[.,](?:\s|$)|(?<=\s)(?:["']?[~\/$]|(?:to|and|then|before|after|when|if|for)\b))"#, flags: "", label: "rm -rf on a system / home path", severity: None },
    Src { re: r#"\b(?:Remove-Item|(?:rm|ri|del|rd|rmdir)(?=[^\n;|&]{0,300}\s-Recurse\b))\b(?=[^\n;|]{0,300}\s-r(?:ec\w*)?\b)(?:\$\{[^}\n]{1,40}\}|&(?!&)|(?<!\s)#|[^\n;|&}#]){0,300}?[\s"'](?<!\bJoin-Path\s{1,3}(?:-Path\s{1,3})?["']?)(?:(?:\$env:USERPROFILE|\$\{env:USERPROFILE\}|\$HOME|~|C:[\\\/]Users[\\\/][^\\\/\s"';|`)]+)(?:[\\\/](?:Documents|Desktop|Downloads|Pictures|Music|Videos|AppData|\.ssh))?|C:(?=[\\\/])(?:[\\\/](?:Users|Program Files(?: \(x86\))?|ProgramData|Windows(?:[\\\/](?!(?:Temp|Prefetch|SoftwareDistribution)\b)[^\s"';|`)]*)?))?)[\\\/]?(?:\*(?:\.\*)?)?["']?\s*(?:$|[;|&)`#,}]|[\d*]?>|\.(?:\s|$)|(?<=\s)-\w)"#, flags: "i", label: "Windows recursive delete", severity: None },
    Src { re: r#"\b(?:rd|rmdir|del|erase)\s+(?=[^\n&|;]{0,200}\/s\b)(?:\/[a-z]\s+){0,6}["']?(?:%USERPROFILE%|%HOMEPATH%|%HOMEDRIVE%%HOMEPATH%|%SystemRoot%|C:\\(?:Users(?:\\(?:%USERNAME%|[^\\\s"'&|;]+))?|Windows)?)\\?(?:\*(?:\.\*)?)?["']?\s*(?:$|[;&|)`>]|\/[a-z]\b)"#, flags: "i", label: "Windows recursive delete", severity: None },
]));
