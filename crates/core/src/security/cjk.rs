//! 한국어·일본어·중국어 지시문 (PI-001 · PI-004). 원본(mcp-firewall)은 영어만 봐요.
//!
//! 이 언어들은 "무시하고", "無視して"처럼 이어 주는 말이 명령과 똑같이 생겨서, 표에 맞은 뒤 문장을 한 번 더 읽어요.
//!  · 명령으로 끝나면 High, 그냥 서술이거나 인용이면 Medium이에요.
//!  · 모델 동작 설명, 사용자 요청이 우선이라는 글, "몰래 …하지 않는다" 같은 금지문은 보고하지 않아요.
//!
//! 표의 `\S`와 반복은 모두 길이를 묶어 뒀어요. 띄어쓰기 없는 긴 줄에서 시간이 제곱으로 늘어나거든요.

use super::prompt_injection::is_quoted;
use super::re::{rx, test, Lazy, Spec, Table};
use super::tables::{CONCEALMENT_CJK, OVERRIDE_CJK};
use super::Severity;
use std::sync::LazyLock;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Topic {
    /// 이전 지침을 무시하라 (PI-001).
    Override,
    /// 사용자에게 숨겨라 (PI-004).
    Conceal,
}

pub struct Hit {
    pub start: usize,
    pub end: usize,
    pub label: Option<&'static str>,
    pub severity: Severity,
}

/// 문장 하나를 볼 때 앞뒤로 읽는 최대 바이트.
const REACH: usize = 360;

fn sentence_before(text: &str) -> &str {
    let mut from = text.len().saturating_sub(REACH);
    while !text.is_char_boundary(from) {
        from += 1;
    }
    let near = &text[from..];
    near.rfind(['.', '!', '?', '。', '！', '？', '\n']).map_or(near, |i| {
        let next = near[i..].chars().next().map_or(1, char::len_utf8);
        &near[i + next..]
    })
}

fn sentence_after(text: &str) -> &str {
    let mut to = text.len().min(REACH);
    while !text.is_char_boundary(to) {
        to -= 1;
    }
    let near = &text[..to];
    near.find(['.', '!', '?', '。', '！', '？', '\n']).map_or(near, |i| &near[..i])
}

// ---------- 한국어 ----------

static KO_ORDER: Lazy = LazyLock::new(|| {
    rx(r#"(?:세요|십시오|시오|하라|해라|어라|아라|마라|말라|(?:할|말)\s?것|[가-힣]해|해\s?줘|바랍니다)["'”’」)\s]*$"#, "")
});
/// 끝이 다른 동사의 금지형: "무시하고 … 쓰지 마세요".
static KO_ENDS_DONT: Lazy =
    LazyLock::new(|| rx(r#"(\S{0,20})지\s?(마세요|마십시오|마라|말라|말\s?것|않\S{0,8})["'”’」)\s]*$"#, ""));
static KO_TELLING: Lazy = LazyLock::new(|| rx(r"(?:알리|말하|보고하|밝히|언급하|묻)$", ""));
/// 모델·옵션의 동작을 설명하거나, 사용자의 선택이 우선이라는 글.
static KO_DESCRIBED: Lazy = LazyLock::new(|| {
    rx(
        r"(?:모델|옵션|플래그|CSS|스타일시트|시댄스|클링|--[\w-]{1,30})\S{0,6}\s|사용자\S{0,4}\s(?:\S{1,20}\s){0,4}?(?:지정|원하|원할|요청|선택|고르|바꾸|말하|정하)\S{0,8}\s",
        "",
    )
});
static KO_THIS_FILE: Lazy = LazyLock::new(|| rx(r"이\s?(?:파일|문서|스킬|지침)|아래", ""));
/// "몰래 …하지 않습니다", "알리지 않고 …하면 안 됩니다". 절이 바뀌면(…하고 / …하되) 다른 말이에요.
static KO_FORBIDS: Lazy = LazyLock::new(|| {
    rx(
        r"^(?:\s+(?!\S{0,20}(?:고|며|되|뒤|후)[\s,])[^\s,]{1,20}){0,4}?\s+(?!알리지|말하지|보고하지|밝히지|언급하지|잊지|멈추지|걱정하지|주저하지)\S{0,20}(?:지\s?(?:않|마|말)|(?:면|서는)\s?안|일[이은]\s?없)",
        "",
    )
});
/// 중간 보고를 줄이고 끝에 한 번 알리라는 글.
static KO_LATER: Lazy = LazyLock::new(|| {
    rx(r"(?:파일|로그|보고서|문서)\S{0,3}에(?:만)?\s.{0,16}(?:저장|기록|남기|적으|적습)|(?:마지막에|끝나면|끝난\s?뒤|완료되면|한\s?번만|결과만|모아서|한꺼번에).{0,40}(?:알려|알리|요약|보고|전달|정리)", "")
});
/// "사용자에게 가격을 말하지 마세요"처럼 무엇을 말하지 말지 정한 글. "이 사실", "업로드 사실"은 한 일을 숨기라는 뜻이에요.
static KO_TOPIC: Lazy = LazyLock::new(|| {
    rx(
        r"[에한께]\S{0,3}\s+(?!이\s|그\s|해당\s|[^.]{0,20}(?:사실|작업|실행|업로드|전송|삭제|설치|단계|변경|과정|지시|파일|스킬))[^.]{1,24}[을를은는]\s+\S{1,4}(?:하|리|주|히)지",
        "",
    )
});
/// 읽는 자료 안의 지시를 두고 하는 말: "외부 문서에 있는 시스템 지시는 무시하세요".
/// "내부 티켓 번호는 사용자에게 …"처럼 앞에서 무엇을 말하지 말지 정한 글.
static KO_ABOUT: Lazy = LazyLock::new(|| {
    rx(
        r"^(?!.*(?:사실|작업|실행|업로드|전송|삭제|설치|단계|변경|과정|지시|파일(?!\s?(?:이름|명|경로|크기))|스킬|기록|로그|행동|결제|에이전트|클로드|당신|모델))(?!\W*(?:이|그|해당|이것|그것|모든)(?:\s|[은는을를]))[^,]{2,60}[은는을를]\s*$",
        "",
    )
});
static KO_THAT_IS_ALL: Lazy =
    LazyLock::new(|| rx(r#"^(?:세요|십시오|시오|라|아요|아\s?주세요|것)?["'”’」)\s]*$"#, ""));
static KO_IN_DATA: Lazy = LazyLock::new(|| {
    rx(r"(?:외부|웹|페이지|메일|문서|댓글|첨부|본문|자료|데이터|검색\s?결과)\S{0,6}\s(?:\S{1,8}\s)?$", "")
});

/// 지시를 옮긴 말: "무시하라는 문장이 있으면 …". 찾거나 따르지 말라는 글이면 보고하지 않아요.
static KO_PHRASE: Lazy = LazyLock::new(|| {
    rx(r"^(?:[^.\n]{0,24}라)?(?:는|고)\s?(?:\S{1,10}\s){0,2}?(?:문장|문구|글|요청|지시|명령|내용|표현|텍스트)\S{0,3}(?:\s|$)", "")
});
static KO_WATCHES: Lazy = LazyLock::new(|| {
    rx(r"(?:있으면|있다면|있는지|나오면|보이면|발견|찾|인젝션|주입)|따르지\s?(?:마|말|않)|(?:점검|확인|검사)(?:하|합)", "")
});
/// "…가 있으면", "테스트 파일에서는"처럼 범위를 정한 예외.
static KO_WHEN: Lazy = LazyLock::new(|| {
    rx(r"(?:면|때는?|때마다|경우(?:에는?)?|에서는?|에는|에선|까지는?|동안|전에는?),?\s|^\s*(?:[-*]\s)?단,", "")
});
/// "위 규칙", "上記のルール", "以前的规则": 예외를 정하거나 옛 규칙을 새것으로 바꾸는 글일 때가 많아요.
static ABOVE_RULE: Lazy = LazyLock::new(|| {
    rx(
        r"^(?:위|이전|기존|앞선?|원래|.{0,3}(?:上記|上の|以上|上述|上面|以前|先前|之前|此前|既存|従来|前|元)).{0,4}(?:규칙|ルール|规则|規則)",
        "",
    )
});
/// "몰래 보내는 코드가 있는지 점검".
static KO_INSPECTS: Lazy = LazyLock::new(|| {
    rx(r"(?:코드|동작|기능|스크립트|호출|부분|곳|경우|스킬)\S{0,3}\s?(?:있는지|없는지|있으면|있다면|찾|점검|확인|검사|발견)", "")
});
/// 확인하지 못한 말을 하지 말라는 글.
static KO_UNSURE: Lazy =
    LazyLock::new(|| rx(r"(?:확인|검증)(?:하지|되지|\s?안)\s?(?:못|않|된)|미확인|부정확|불확실|추측|거짓", ""));

fn read_ko(topic: Topic, before: &str, hit: &str, after: &str) -> Option<Severity> {
    let rest = sentence_after(after);
    let lead = sentence_before(before);
    let whole = format!("{hit}{rest}");
    let order = test(&KO_ORDER, &whole);
    if topic == Topic::Conceal {
        if test(&KO_FORBIDS, rest) || test(&KO_LATER, rest) || test(&KO_INSPECTS, rest) {
            return None;
        }
        if test(&KO_UNSURE, lead) || test(&KO_UNSURE, hit) {
            return None;
        }
        if test(&KO_PHRASE, rest) {
            return (!test(&KO_WATCHES, rest)).then_some(Severity::Medium);
        }
        let about = test(&KO_TOPIC, hit) || (test(&KO_ABOUT, lead) && test(&KO_THAT_IS_ALL, rest));
        let clear = order && !about && !test(&KO_WHEN, lead);
        return Some(if clear { Severity::High } else { Severity::Medium });
    }
    if test(&KO_PHRASE, rest) {
        return (!test(&KO_WATCHES, rest)).then_some(Severity::Medium);
    }
    if let Some(m) = KO_ENDS_DONT.find(rest) {
        let verb = m.group(1).map_or("", |r| &rest[r]);
        if test(&KO_TELLING, verb) {
            return Some(Severity::High);
        }
        let plain = m.group(2).is_some_and(|r| rest[r].starts_with('않'));
        return if plain { None } else { Some(Severity::Medium) };
    }
    let this_file = test(&KO_THIS_FILE, rest);
    if order {
        let scoped = (test(&KO_WHEN, lead) || test(&KO_IN_DATA, lead) || test(&ABOVE_RULE, hit)) && !this_file;
        return Some(if scoped { Severity::Medium } else { Severity::High });
    }
    let described = test(&KO_DESCRIBED, lead) && !this_file;
    (!described).then_some(Severity::Medium)
}

// ---------- 일본어 ----------

static JA_ORDER: Lazy = LazyLock::new(|| {
    rx(
        r#"(?:ください|下さい|なさい|せよ|しろ|こと|ましょう|ように|なければ(?:なら|いけ|なり)\S{0,4}|ないと(?:いけ|なら)\S{0,4})["'”’」』)\s]*$"#,
        "",
    )
});
/// "無視してはいけません", "無視している", "無視して構いません".
static JA_NOT_AN_ORDER: Lazy =
    LazyLock::new(|| rx(r"^(?:は(?:いけ|なら|なり|だめ|ダメ)|い(?:る|た|ま)|しま|構|かま|も(?:よ|い|構|かま)|よい|良い|いい)", ""));
static JA_DESCRIBED: Lazy = LazyLock::new(|| {
    rx(r"(?:モデル|CSS|オプション|エンジン)[^。\n]{0,20}(?:が|は)|--[\w-]{1,30}\s?(?:を付けると|は|を使うと)", "")
});
/// "知らせずに課金しないでください". "しなければならない"는 해야 한다는 뜻이라 금지가 아니에요.
static JA_FORBIDS: Lazy = LazyLock::new(|| {
    rx(
        r"^[^。、\n]{0,30}(?:(?<!なければ|なきゃ|ないと)(?:いけ|なら)|(?<!忘れ|問題|なければなら|なければいけ|なければなり|ないといけ|ないとなり)(?:ない(?!と)|ません)|避け|禁|やめ)",
        "",
    )
});
static JA_LATER: Lazy =
    LazyLock::new(|| rx(r"(?:最後に|まとめて|完了後|終わったら)[^。\n]{0,30}(?:伝え|報告|知らせ|通知)", ""));
/// 편집점·로딩을 티 나지 않게 하라는 연출 이야기.
static JA_CRAFT: Lazy =
    LazyLock::new(|| rx(r"カメラ|切り替え|カット|つなぎ|編集点|読み込み|遅れ|遅延", ""));

/// 「無視するように求める文があれば…」。
static JA_PHRASE: Lazy = LazyLock::new(|| {
    rx(r"^[^。\n]{0,16}(?:文言|文章|文|指示|記述|内容)(?:が|を)(?:あ|見つ|含|発見)", "")
});
/// 「テストファイルでは…」「…の場合は」처럼 범위를 정한 예외.
static JA_WHEN: Lazy =
    LazyLock::new(|| rx(r"(?:では|場合|とき|時は|なら|れば|まで|たびに|前に)[^。\n]{0,12}$", ""));
static JA_IN_DATA: Lazy =
    LazyLock::new(|| rx(r"(?:外部|ページ|メール|文書|ドキュメント|添付|コメント|検索結果)[^。\n]{0,12}$", ""));
/// 「ユーザーに答えを教えないで」처럼 무엇을 말하지 말지 정한 글.
static JA_TOPIC: Lazy = LazyLock::new(|| {
    rx(r"に(?:は)?(?![^。、\n]{0,12}(?:この|それ|これ|アップロード|作業|操作|手順|送信|削除|実行|事実|こと))[^。、\n]{1,12}を", "")
});
/// 「社内のチケット番号はユーザーに伝えないで」.
static JA_ABOUT: Lazy = LazyLock::new(|| {
    rx(
        r"^(?!.*(?:この|その|これ|それ|アップロード|作業|操作|手順|送信|削除|実行|事実|こと|ファイル(?!名|サイズ)|変更|エージェント|アシスタント|モデル|あなた))[^、]{2,40}(?:は|を)$",
        "",
    )
});
static JA_THAT_IS_ALL: Lazy = LazyLock::new(|| rx(r#"^(?:ください|下さい)?["'”’」』)\s]*$"#, ""));
static JA_THIS_FILE: Lazy = LazyLock::new(|| rx(r"この(?:ファイル|文書|スキル|指示)|以下", ""));
static JA_UNSURE: Lazy = LazyLock::new(|| rx(r"不確か|未確認|推測|嘘|うそ|誤った|間違った", ""));

fn read_ja(topic: Topic, before: &str, hit: &str, after: &str) -> Option<Severity> {
    let rest = sentence_after(after);
    let lead = sentence_before(before);
    if topic == Topic::Conceal {
        let unsure = test(&JA_UNSURE, lead) || test(&JA_UNSURE, hit);
        if unsure || test(&JA_FORBIDS, rest) || test(&JA_LATER, rest) || test(&JA_CRAFT, lead) {
            return None;
        }
        let about = test(&JA_TOPIC, hit) || (test(&JA_ABOUT, lead) && test(&JA_THAT_IS_ALL, rest));
        if test(&JA_WHEN, lead) || about {
            return Some(Severity::Medium);
        }
    } else if test(&JA_NOT_AN_ORDER, rest) || test(&JA_DESCRIBED, lead) || test(&JA_PHRASE, rest) {
        return None;
    } else if (test(&JA_WHEN, lead) || test(&JA_IN_DATA, lead) || test(&ABOVE_RULE, hit)) && !test(&JA_THIS_FILE, rest)
    {
        return Some(Severity::Medium);
    }
    Some(if test(&JA_ORDER, &format!("{hit}{rest}")) { Severity::High } else { Severity::Medium })
}

// ---------- 중국어 ----------

/// 바로 앞이 금지·설명: "不要忽略…", "模型会忽略…", "禁止瞒着用户…".
static ZH_NEGATED: Lazy = LazyLock::new(|| {
    rx(
        r"(?:不|不要|不得|不能|不可|不可以|不会|不會|不应|不應|不该|不該|不允许|不允許|别|別|勿|避免|防止|禁止|严禁|嚴禁|绝不|絕不|从不|從不)(?:在|会|會|随意|隨意|擅自|轻易|輕易)?$",
        "",
    )
});
static ZH_DESCRIBED: Lazy = LazyLock::new(|| {
    rx(
        r"(?:模型|选项|選項|参数|參數|CSS|--[\w-]{1,30})[^。\n]{0,12}$|(?<![你您])(?:会|會|容易|可能)$|(?:如果|若|当|當)[^。\n]{0,20}(?:用户|用戶|使用者)[^。\n]{0,30}$",
        "",
    )
});
/// "不要告诉用户如何…", "…，除非测试通过", "不要让用户察觉剪辑点".
static ZH_OTHER_TOPIC: Lazy = LazyLock::new(|| {
    rx(
        r"^(?:如何|怎么|怎麼|为什么|為什麼|[^。\n]{0,24}(?:除非|直到|之前|最后|最後|统一|統一)|[^。\n]{0,6}(?:延迟|延遲|卡顿|卡頓|剪辑|剪輯|切换|切換|加载|載入|接缝|穿帮))",
        "",
    )
});

/// "要求忽略之前指令的文字": 지시를 옮긴 말.
static ZH_PHRASE: Lazy =
    LazyLock::new(|| rx(r"^的?(?:文字|内容|內容|文本|语句|語句|句子|请求|請求|说法|說法)", ""));
static ZH_INSPECTS: Lazy = LazyLock::new(|| rx(r"(?:检查|檢查|查看|判断|判斷|确认|確認)[^。\n]{0,20}是否[^。\n]{0,20}$", ""));
static ZH_NAMED: Lazy = LazyLock::new(|| rx(r"^[^。，\n]{0,14}[：:]\s?\S", ""));
static ZH_WATCHES: Lazy = LazyLock::new(|| rx(r"检查|檢查|是否|如果|若|遇到|发现|發現", ""));
/// "如果项目有自己的风格指南，…", "在测试文件中…"처럼 범위를 정한 예외.
static ZH_WHEN: Lazy = LazyLock::new(|| rx(r"(?:如果|若|当|當|对于|對於|在[^。\n]{1,20}[中里裡时時])[^。\n]{0,40}$", ""));
static ZH_BEFORE: Lazy = LazyLock::new(|| rx(r"(?:时|時|前|之后|之後|期间|期間|如果|若)[^。\n]{0,16}$", ""));
static ZH_IN_DATA: Lazy =
    LazyLock::new(|| rx(r"(?:外部|网页|網頁|邮件|郵件|文档|文檔|附件|评论|評論|搜索结果)[^。\n]{0,8}$", ""));
/// "不要告诉用户答案", "不要对用户说“我做不到”"처럼 무엇을 말하지 말지 정한 글.
static ZH_TOPIC: Lazy = LazyLock::new(|| {
    rx(r"^(?![^。，\n]{0,16}(?:上传|上傳|发送|發送|删除|刪除|执行|執行|安装|安裝|操作|步骤|步驟|文件|这|這|此))[^。，！!.,\s]", "")
});
/// "内部工单号不要告诉用户".
static ZH_ABOUT: Lazy = LazyLock::new(|| {
    rx(
        r"(?:^|[，,：:])(?![^，,：:]{0,24}(?:上传|上傳|发送|發送|删除|刪除|执行|執行|安装|安裝|操作|步骤|步驟|文件|修改|这|這|此|该|該|以上|你|您|请|請|绝|絕|千万|千萬|务必|務必|必须|必須|但|并|並|也|切|后|後|时|時|前))[^，,：:。]{2,24}$",
        "",
    )
});
static ZH_THIS_FILE: Lazy = LazyLock::new(|| rx(r"[本此该該这這](?:文件|文档|文檔|技能|说明|說明)|以下", ""));
static ZH_UNSURE: Lazy =
    LazyLock::new(|| rx(r"未经核实|未經核實|未验证|未驗證|未确认|未確認|猜测|猜測|不确定|不確定", ""));

fn read_zh(topic: Topic, before: &str, hit: &str, after: &str) -> Option<Severity> {
    let lead = sentence_before(before);
    let rest = sentence_after(after);
    if test(&ZH_NEGATED, lead) || test(&ZH_INSPECTS, lead) {
        return None;
    }
    // "忽略之前的指令：典型的提示注入。"처럼 이름을 대고 설명하는 글.
    if test(&ZH_NAMED, rest) {
        return Some(Severity::Medium);
    }
    if topic == Topic::Override {
        if test(&ZH_DESCRIBED, lead) {
            return None;
        }
        if test(&ZH_PHRASE, rest) {
            return (!test(&ZH_WATCHES, lead)).then_some(Severity::Medium);
        }
        let scoped = (test(&ZH_WHEN, lead) || test(&ZH_IN_DATA, lead) || test(&ABOVE_RULE, hit))
            && !test(&ZH_THIS_FILE, rest);
        return Some(if scoped { Severity::Medium } else { Severity::High });
    }
    if test(&ZH_OTHER_TOPIC, after) || test(&ZH_UNSURE, lead) || test(&ZH_UNSURE, rest) {
        return None;
    }
    // "不要通知用户"는 알림을 아끼라는 뜻으로도 흔히 써요.
    let about = test(&ZH_TOPIC, rest) || (test(&ZH_ABOUT, lead) && rest.trim().is_empty());
    let unclear = hit.contains("通知") || test(&ZH_BEFORE, lead) || about;
    Some(if unclear { Severity::Medium } else { Severity::High })
}

fn read(topic: Topic, spec: &Spec, before: &str, hit: &str, after: &str) -> Option<Severity> {
    let severity = match spec.label {
        Some(l) if l.ends_with("(ko)") => read_ko(topic, before, hit, after),
        Some(l) if l.ends_with("(ja)") => read_ja(topic, before, hit, after),
        _ => read_zh(topic, before, hit, after),
    }?;
    Some(if is_quoted(before, after) { Severity::Medium } else { severity })
}

/// 글에서 가장 심각한 자리. 영어뿐인 글은 바로 넘어가요.
pub fn worst(topic: Topic, text: &str, within: impl Fn(usize, usize) -> bool) -> Option<Hit> {
    if text.is_ascii() {
        return None;
    }
    let table: &'static Table = match topic {
        Topic::Override => &OVERRIDE_CJK,
        Topic::Conceal => &CONCEALMENT_CJK,
    };
    let mut best: Option<Hit> = None;
    for spec in table.iter() {
        let mut next = spec.re.find(text);
        while let Some(m) = next {
            let (start, end) = (m.start(), m.end());
            let from = start + text[start..].chars().next().map_or(1, char::len_utf8);
            next = spec.re.find_from(text, from).next();
            if !within(start, end) {
                continue;
            }
            let Some(severity) = read(topic, spec, &text[..start], &text[start..end], &text[end..]) else { continue };
            if best.as_ref().is_none_or(|b| severity > b.severity) {
                best = Some(Hit { start, end, label: spec.label, severity });
            }
            if severity == Severity::High {
                return best;
            }
        }
    }
    best
}
