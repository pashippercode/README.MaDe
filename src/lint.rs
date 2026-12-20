use percent_encoding::percent_decode_str;
use regex::Regex;
use serde::Serialize;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub const VALID_MODES: [&str; 5] = ["tech", "critique", "banter", "readme", "doc"];

const EMOJI_CHARS: [char; 20] = [
    '🚀', '🔧', '✨', '💡', '✅', '🔥', '📌', '🎯', '💩', '😡', '🥱', '😩', '🫠', '💀', '👿', '🤬',
    '😅', '😭', '🙏', '🥹',
];

const COPIED_MEME_URLS: [&str; 7] = [
    "en.wikipedia.org/wiki/openwashing",
    "gta.fandom.com/wiki/claude",
    "minecraft-forbric-mod-loader/issues/59",
    "cjjc.weblio.jp/content/%e8%bf%87%e6%97%b6",
    "cjjc.weblio.jp/content/过时",
    "baike.baidu.com/item/%e5%82%bb%e5%ad%90/1203902",
    "baike.baidu.com/item/傻子/1203902",
];

#[derive(Debug, Clone)]
pub struct InvalidMode(pub String);

impl fmt::Display for InvalidMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Invalid mode \"{}\". Expected one of: {}",
            self.0,
            VALID_MODES.join(", ")
        )
    }
}

impl std::error::Error for InvalidMode {}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Issue {
    pub rule_id: String,
    pub line: usize,
    #[serde(rename = "match")]
    pub matched: String,
    pub message: String,
    pub excerpt: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LintStats {
    pub word_count: usize,
    pub cjk_count: usize,
    pub exclaim_count: usize,
    pub exclaim_per_1k: f64,
    pub profanity_count: usize,
    pub profanity_per_1k: f64,
    pub flavor_count: usize,
    pub flavor_per_1k: f64,
    pub link_count: usize,
    pub link_per_1k: f64,
    pub image_count: usize,
    pub heading_count: usize,
    pub roar_heading_count: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LintResult {
    pub mode: String,
    pub pass: bool,
    pub errors: Vec<Issue>,
    pub warnings: Vec<Issue>,
    pub stats: LintStats,
}

pub fn is_valid_mode(mode: &str) -> bool {
    VALID_MODES.contains(&mode)
}

macro_rules! regex_static {
    ($name:ident, $pattern:expr) => {
        fn $name() -> &'static Regex {
            static CELL: OnceLock<Regex> = OnceLock::new();
            CELL.get_or_init(|| Regex::new($pattern).expect("内置正则必须可编译"))
        }
    };
}

regex_static!(re_heading, r"^[ \t]*(#{1,6})\s+(.*)$");
regex_static!(re_doc_heading, r"^\s*(#{1,6})\s+(.*)$");
regex_static!(
    re_punct,
    r#"(?i)(?:——|……|[「」]|[（(]\s*(?:笑|不是|划掉|大雾|雾|逃|光速逃|狗头|手动狗头|滑稽|误|bushi|恼|大恼|迫真|喜|悲|男人叹气声)\s*[）)])"#
);
regex_static!(
    re_punct_tech,
    r#"(?i)(?:……|[「」]|[（(]\s*(?:笑|不是|划掉|大雾|雾|逃|光速逃|狗头|手动狗头|滑稽|误|bushi|恼|大恼|迫真|喜|悲|男人叹气声)\s*[）)])"#
);
regex_static!(
    re_ai_cliche,
    r"(?:综上所述|显而易见|不难发现|毫无疑问|毋庸置疑|不可否认的是|归根结底|由此可见|双刃剑|未来可期|任重而道远|值得我们深思|欢迎批评指正|希望本文对你有所帮助|敬请谅解|抛砖引玉|才疏学浅|赋能|抓手|闭环|底层逻辑|痛点|护城河|降维打击|颗粒度|顶层设计|全链路|丝滑流畅|优雅地解决|干货满满|一文读懂)"
);
regex_static!(
    re_storyteller,
    r"(?:江湖上|瞅见|先把结论撂这|把结论撂这|先交体验税|交体验税|丑话说在前头|气死您|气死你|好家伙|差点气笑了)"
);
regex_static!(
    re_fig_caption,
    r"(?:如图所示|如下图所示|见下图|图\s*[1-9一二三四五六七八九十]\s*[：:])"
);
regex_static!(
    re_llm_transition,
    r"(?:更幽默的是|更猎奇的是|更要命的是|最他妈幽默的是|这就好比|平心而论|说穿了|猛一听|先省流[：:]|以下是测评)"
);
regex_static!(re_profanity, r"他妈|死老冯|傻逼|狗屎");
regex_static!(re_banned_meme, r"嘉豪");
regex_static!(
    re_jiahao_context,
    r#"(?:废除|提议|别再|不要再用|停止|滥用|叫\s*[“"']?嘉豪|重归名字)"#
);
regex_static!(
    re_copied_trope,
    r"(?i)(?:2147483648|睾丸[^\n。！？!?]{0,14}(?:溢出|吓爆)|吓爆[^\n。！？!?]{0,10}睾丸|大脑空指针|与此同时[，,\s]*这是|PowerPoint(?:™|\(TM\))?\s*在\s*\d+\s*普朗克|Winacunix|集成?百家之短)"
);
regex_static!(
    re_boomer_trope,
    r"(?:波将金村?|等待戈多|西西弗斯|布雷顿森林|阿喀琉斯|塔西佗|卡夫卡式?|奥威尔式?|堂吉诃德|巴甫洛夫|缄默誓言)"
);
regex_static!(re_seo_alt, r"(?:表情包|梗图|截图展示|示意图|画面展示|配图)");
regex_static!(
    re_flavor,
    r"(?:很显然|实际上|令人蒙古|暂时蒙古|蒙古|溜溜梅|无损音频|小克|狗屁通|大肥鱼|大烧货|哈基米|普朗克|雷霆|力大砖飞|精品大果|死老冯|司凤|轮椅|赤石|野狗|草台班子|内部状态机|绷不住|拉屎|说是|只能说|什么意味|是这样的吗|给[^\n，,。！？!?]{1,14}操飞|。[？！?!]|。。+|™)"
);
regex_static!(re_model_group_1, r"(?:无损音频|小克)");
regex_static!(re_model_group_2, r"(?:狗屁通|生成式预训练转换器)");
regex_static!(re_model_group_3, r"大肥鱼");
regex_static!(re_model_group_4, r"大烧货");
regex_static!(re_model_group_5, r"哈基米");
regex_static!(re_blockquote, r"(?m)^[ \t]*>.*$");
regex_static!(
    re_bold_dialogue,
    r#"(?m)^[ \t]*\*\*[ \t]*["“][^"\n”]*["”][ \t]*\*\*[ \t]*$"#
);
regex_static!(
    re_quoted_target,
    r#"(?s)["“]\s*(?:这|它)?(?:并?不是|并非)[^"”\n]{0,20}(?:……|\.{3}|…)[^"”\n]{0,20}而是[^"”\n]{0,10}["”]"#
);
regex_static!(
    re_meta_paren,
    r"[（(][^）)\n]*(?:通常包含|常见于|满篇|全是|往往包含|比如|例如)[^）)\n]*[）)]"
);
regex_static!(re_frontmatter, r"(?s)\A---\n.*?\n---(?:\n|\z)");
regex_static!(
    re_ignore_block,
    r"(?s)<!--\s*lint-cubk-ignore-start\s*-->.*?(?:<!--\s*lint-cubk-ignore-end\s*-->|\z)"
);
regex_static!(re_html_comment, r"(?s)<!--.*?-->");
regex_static!(re_word, r"[A-Za-z0-9]+(?:['’-][A-Za-z0-9]+)*");
regex_static!(re_html_img, r"(?i)<img\b([^>]*)>");
regex_static!(
    re_img_src,
    r#"(?i)\bsrc\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s"'=<>`]+))"#
);
regex_static!(
    re_img_alt,
    r#"(?i)\balt\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s"'=<>`]+))"#
);
regex_static!(re_img_title, r#"^(.*?)\s+(?:"[^"]*"|'[^']*')\s*$"#);

fn blank_keep_newlines(segment: &str) -> String {
    segment
        .chars()
        .map(|c| if c == '\n' { '\n' } else { ' ' })
        .collect()
}

fn mask_with_regex(text: &str, re: &Regex) -> String {
    re.replace_all(text, |caps: &regex::Captures<'_>| {
        blank_keep_newlines(caps.get(0).map(|m| m.as_str()).unwrap_or(""))
    })
    .into_owned()
}

fn strip_fences(text: &str) -> String {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut out = String::new();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        let marker = if line.starts_with("```") {
            Some("```")
        } else if line.starts_with("~~~") {
            Some("~~~")
        } else {
            None
        };
        if let Some(marker) = marker {
            let close = (i + 1..lines.len()).find(|&j| {
                lines[j].starts_with(marker) && lines[j].trim_end_matches([' ', '\t']) == marker
            });
            if let Some(j) = close {
                for (k, item) in lines.iter().enumerate().take(j + 1).skip(i) {
                    out.push_str(&blank_keep_newlines(item));
                    if k < lines.len() - 1 {
                        out.push('\n');
                    }
                }
                i = j + 1;
                continue;
            }
        }
        out.push_str(line);
        if i < lines.len() - 1 {
            out.push('\n');
        }
        i += 1;
    }
    out
}

fn strip_inline_code(text: &str) -> String {
    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut out = String::new();
    let mut i = 0;
    while i < len {
        if bytes[i] == b'`' {
            let mut n = 0;
            while i + n < len && bytes[i + n] == b'`' {
                n += 1;
            }
            let mut j = i + n;
            let mut close = None;
            while j < len && bytes[j] != b'\n' {
                if bytes[j] == b'`' {
                    let mut m = 0;
                    while j + m < len && bytes[j + m] == b'`' {
                        m += 1;
                    }
                    if m >= n {
                        close = Some(j);
                        break;
                    }
                    j += m;
                    continue;
                }
                j += 1;
            }
            if let Some(j) = close {
                out.push_str(&blank_keep_newlines(&text[i..j + n]));
                i = j + n;
            } else {
                out.push('`');
                i += 1;
            }
        } else {
            let ch = text[i..].chars().next().expect("非空切片必有字符");
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

fn strip_code_and_comments(markdown: &str, mode: &str) -> String {
    let mut text = markdown.replace("\r\n", "\n");

    text = mask_with_regex(&text, re_frontmatter());
    text = strip_fences(&text);
    text = mask_with_regex(&text, re_ignore_block());

    if mode == "doc" {
        let mut lines: Vec<String> = text.split('\n').map(str::to_string).collect();
        let mut ignore_level = 0usize;
        let doc_heading = re_doc_heading();
        let hey_deepseek = Regex::new(r"hey\s+deepseek").expect("正则合法");
        for line in lines.iter_mut() {
            let (level, heading_text) = match doc_heading.captures(line) {
                Some(caps) => (
                    caps.get(1).map_or(0, |m| m.as_str().len()),
                    caps.get(2).map_or("", |m| m.as_str()).to_string(),
                ),
                None => (0, String::new()),
            };
            if level > 0 {
                if ignore_level > 0 && level <= ignore_level {
                    ignore_level = 0;
                }
                if hey_deepseek.is_match(&heading_text) {
                    ignore_level = level;
                    continue;
                }
            }
            if ignore_level > 0 {
                *line = " ".repeat(line.chars().count());
            }
        }
        text = lines.join("\n");
    }

    text = mask_with_regex(&text, re_html_comment());
    strip_inline_code(&text)
}

fn is_cjk(c: char) -> bool {
    ('\u{4e00}'..='\u{9fff}').contains(&c)
}

fn mask_markdown_links_and_images(text: &str, mask_images: bool, mask_link_urls: bool) -> String {
    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut out = String::new();
    let mut i = 0;

    while i < len {
        let is_image = bytes[i] == b'!' && i + 1 < len && bytes[i + 1] == b'[';
        let is_link_start = is_image || bytes[i] == b'[';

        if !is_link_start {
            let ch = text[i..].chars().next().expect("非空切片必有字符");
            out.push(ch);
            i += ch.len_utf8();
            continue;
        }

        let bracket_open = if is_image { i + 1 } else { i };
        let mut j = bracket_open + 1;
        let mut bracket_depth = 1i32;
        while j < len && bytes[j] != b'\n' && bracket_depth > 0 {
            if bytes[j] == b'[' {
                bracket_depth += 1;
            } else if bytes[j] == b']' {
                bracket_depth -= 1;
            }
            j += 1;
        }

        if bracket_depth != 0 || j >= len || bytes[j] != b'(' {
            let ch = text[i..].chars().next().expect("非空切片必有字符");
            out.push(ch);
            i += ch.len_utf8();
            continue;
        }

        let paren_open = j;
        let mut k = paren_open + 1;
        let mut paren_depth = 1i32;
        while k < len && bytes[k] != b'\n' && paren_depth > 0 {
            if bytes[k] == b'(' {
                paren_depth += 1;
            } else if bytes[k] == b')' {
                paren_depth -= 1;
            }
            k += 1;
        }

        if paren_depth != 0 {
            let ch = text[i..].chars().next().expect("非空切片必有字符");
            out.push(ch);
            i += ch.len_utf8();
            continue;
        }

        let full_end = k;
        let url_part = &text[paren_open + 1..full_end - 1];
        let url_trim = url_part.trim();
        let is_http = {
            let lower = url_trim.to_lowercase();
            lower.starts_with("http://") || lower.starts_with("https://")
        };
        let is_local_link = url_trim.starts_with('#')
            || url_trim.starts_with('/')
            || url_trim.starts_with("./")
            || url_trim.starts_with("../");

        if is_image && mask_images {
            out.push_str(&" ".repeat(text[i..full_end].chars().count()));
        } else if !is_image && mask_link_urls && (is_http || is_local_link) {
            out.push_str(&text[i..=paren_open]);
            out.push_str(&" ".repeat(url_part.chars().count()));
            out.push(')');
        } else {
            out.push_str(&text[i..full_end]);
        }
        i = full_end;
    }

    out
}

pub fn preprocess_markdown(markdown: &str, mode: &str) -> String {
    let mut text = strip_code_and_comments(markdown, mode);
    text = mask_with_regex(&text, re_blockquote());
    text = mask_with_regex(&text, re_bold_dialogue());
    text = mask_markdown_links_and_images(&text, true, true);
    text = mask_with_regex(&text, re_quoted_target());
    text = mask_with_regex(&text, re_meta_paren());
    text
}

fn excerpt_of(raw: &str) -> String {
    raw.trim().chars().take(90).collect()
}

fn next_char_len(text: &str, pos: usize) -> usize {
    text[pos..].chars().next().map_or(1, |c| c.len_utf8())
}

fn is_not_but_terminator(c: char) -> bool {
    matches!(c, '\n' | '，' | ',' | '。' | '！' | '？' | '!' | '?')
}

fn not_but_prefix(line: &str, core_start: usize) -> Option<usize> {
    if let Some(prev) = line[..core_start].chars().next_back() {
        if prev == '这' || prev == '它' {
            return Some(core_start - prev.len_utf8());
        }
    }
    for (idx, ch) in line[..core_start].char_indices().rev().take(7) {
        if ch == '真' && line[idx..core_start].starts_with("真正") {
            let between = &line[idx + "真正".len()..core_start];
            if between.chars().count() <= 6 && between.chars().all(|c| !is_not_but_terminator(c)) {
                return Some(idx);
            }
        }
    }
    None
}

fn scan_not_but_tail(line: &str, mut j: usize, require_comma: bool) -> Option<usize> {
    let max_chars = if require_comma { 35 } else { 45 };
    let mut consumed = 0usize;
    loop {
        if consumed > 0 {
            if require_comma {
                if let Some(c) = line[j..].chars().next() {
                    if c == '，' || c == ',' {
                        let mut k = j + c.len_utf8();
                        while k < line.len() {
                            let w = line[k..].chars().next().expect("非空切片必有字符");
                            if w.is_whitespace() {
                                k += w.len_utf8();
                            } else {
                                break;
                            }
                        }
                        if line[k..].starts_with("而是") {
                            return Some(k + "而是".len());
                        }
                    }
                }
            } else if line[j..].starts_with("而是") {
                return Some(j + "而是".len());
            }
        }
        if consumed >= max_chars {
            return None;
        }
        if line[j..].starts_with("并不是")
            || line[j..].starts_with("并非")
            || line[j..].starts_with("不是")
        {
            return None;
        }
        let c = line[j..].chars().next()?;
        if c == '\n' || matches!(c, '。' | '！' | '？' | '!' | '?') {
            return None;
        }
        j += c.len_utf8();
        consumed += 1;
    }
}

fn find_not_but(line: &str, require_comma: bool) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    while pos < line.len() {
        let rest = &line[pos..];
        let core_len = if rest.starts_with("并不是") {
            "并不是".len()
        } else if rest.starts_with("并非") {
            "并非".len()
        } else if rest.starts_with("不是") {
            "不是".len()
        } else {
            0
        };
        if core_len == 0 {
            pos += next_char_len(line, pos);
            continue;
        }
        let start = if require_comma {
            match not_but_prefix(line, pos) {
                Some(start) => start,
                None => {
                    pos += next_char_len(line, pos);
                    continue;
                }
            }
        } else {
            pos
        };
        if let Some(end) = scan_not_but_tail(line, pos + core_len, require_comma) {
            out.push((start, end));
            pos = end;
            continue;
        }
        pos += next_char_len(line, pos);
    }
    out
}

fn find_cyber_slop(line: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    while let Some(rel) = line[pos..].find("赛博") {
        let i = pos + rel;
        let after = i + "赛博".len();
        let rest = &line[after..];
        if rest.starts_with("朋克") || rest.starts_with("空间") || rest.starts_with("卖淫") {
            pos = after;
            continue;
        }
        let mut end = after;
        let mut count = 0usize;
        while count < 4 {
            let Some(c) = line[end..].chars().next() else {
                break;
            };
            if is_cjk(c) || c.is_ascii_alphanumeric() {
                end += c.len_utf8();
                count += 1;
            } else {
                break;
            }
        }
        if count > 0 {
            out.push((i, end));
            pos = end;
        } else {
            pos = after;
        }
    }
    out
}

fn find_slang_syntax(line: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    for (i, _) in line.match_indices("死老冯") {
        let before = &line[..i];
        let trimmed = before.trim_end_matches(char::is_whitespace);
        let ok_prefix = trimmed.is_empty()
            || trimmed
                .chars()
                .next_back()
                .is_some_and(|c| matches!(c, '。' | '！' | '？' | '!' | '?'));
        let next = line[i + "死老冯".len()..].chars().next();
        if ok_prefix
            && matches!(
                next,
                Some('，') | Some(',') | Some('！') | Some('!') | Some('。')
            )
        {
            out.push((i, i + "死老冯".len()));
        }
    }
    out
}

fn is_single_emoji_line(line: &str) -> bool {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return false;
    }
    let mut chars = trimmed.char_indices();
    let Some((_, first)) = chars.next() else {
        return false;
    };
    if !is_extended_pictographic(first) {
        return false;
    }
    let mut pending_zwj = false;
    for (idx, c) in chars {
        if c == '\u{fe0f}' {
            continue;
        }
        if c == '\u{200d}' {
            if pending_zwj {
                return false;
            }
            pending_zwj = true;
            continue;
        }
        if pending_zwj && is_extended_pictographic(c) {
            pending_zwj = false;
            continue;
        }
        let _ = idx;
        return false;
    }
    !pending_zwj
}

fn is_extended_pictographic(c: char) -> bool {
    matches!(c,
        '\u{00a9}' | '\u{00ae}' | '\u{203c}' | '\u{2049}' | '\u{2122}' | '\u{2139}'
        | '\u{2194}'..='\u{2199}' | '\u{21a9}'..='\u{21aa}' | '\u{231a}'..='\u{231b}'
        | '\u{2328}' | '\u{2388}' | '\u{23cf}' | '\u{23e9}'..='\u{23f3}'
        | '\u{23f8}'..='\u{23fa}' | '\u{24c2}' | '\u{25aa}'..='\u{25ab}'
        | '\u{25b6}' | '\u{25c0}' | '\u{25fb}'..='\u{25fe}' | '\u{2600}'..='\u{27bf}'
        | '\u{2934}'..='\u{2935}' | '\u{2b05}'..='\u{2b07}' | '\u{2b1b}'..='\u{2b1c}'
        | '\u{2b50}' | '\u{2b55}' | '\u{3030}' | '\u{303d}' | '\u{3297}' | '\u{3299}'
        | '\u{1f000}'..='\u{1f0ff}' | '\u{1f100}'..='\u{1f1ff}' | '\u{1f200}'..='\u{1f2ff}'
        | '\u{1f300}'..='\u{1f5ff}' | '\u{1f600}'..='\u{1f64f}' | '\u{1f680}'..='\u{1f6ff}'
        | '\u{1f700}'..='\u{1f77f}' | '\u{1f780}'..='\u{1f7ff}' | '\u{1f800}'..='\u{1f8ff}'
        | '\u{1f900}'..='\u{1f9ff}' | '\u{1fa00}'..='\u{1faff}' | '\u{1fc00}'..='\u{1fffd}'
    )
}

fn count_exclaims(line: &str) -> usize {
    let chars: Vec<char> = line.chars().collect();
    let mut count = 0usize;
    for (i, c) in chars.iter().enumerate() {
        if *c == '！' {
            count += 1;
        } else if *c == '!' {
            let prev = if i > 0 { Some(chars[i - 1]) } else { None };
            let next = chars.get(i + 1).copied();
            if prev != Some('=') && prev != Some('!') && next != Some('=') {
                count += 1;
            }
        }
    }
    count
}

fn safe_decode(input: &str) -> String {
    percent_decode_str(input).decode_utf8_lossy().into_owned()
}

fn count_cjk(text: &str) -> usize {
    text.chars().filter(|c| is_cjk(*c)).count()
}

fn count_words_and_cjk(text: &str) -> usize {
    count_cjk(text) + re_word().find_iter(text).count()
}

fn round2(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

fn line_of(text: &str, byte_index: usize) -> usize {
    text[..byte_index].bytes().filter(|b| *b == b'\n').count() + 1
}

struct FoundUrl {
    url: String,
    line: usize,
}

fn url_stop_char(c: char) -> bool {
    c.is_whitespace()
        || matches!(
            c,
            '<' | '>' | '"' | '\'' | '`' | '，' | '。' | '！' | '？' | '；' | '：' | '）' | ')'
        )
}

fn extract_urls(text: &str) -> Vec<FoundUrl> {
    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut urls: Vec<FoundUrl> = Vec::new();
    let mut i = 0;

    while i < len {
        if bytes[i] == b']' && i + 1 < len && bytes[i + 1] == b'(' {
            let mut k = i + 2;
            let mut depth = 1i32;
            while k < len && bytes[k] != b'\n' && depth > 0 {
                if bytes[k] == b'(' {
                    depth += 1;
                } else if bytes[k] == b')' {
                    depth -= 1;
                }
                k += 1;
            }
            if depth == 0 {
                let candidate = text[i + 2..k - 1].trim();
                let lower = candidate.to_lowercase();
                if lower.starts_with("http://") || lower.starts_with("https://") {
                    urls.push(FoundUrl {
                        url: candidate.to_string(),
                        line: line_of(text, i),
                    });
                }
                i = k;
                continue;
            }
        }
        i += 1;
    }

    for m in Regex::new(r"(?i)https?://")
        .expect("正则合法")
        .find_iter(text)
    {
        let start = m.start();
        if let Some(prev) = text[..start].chars().next_back() {
            if prev == '(' || prev.is_ascii_alphanumeric() || prev == '_' {
                continue;
            }
        }
        let mut end = start;
        while end < len {
            let c = text[end..].chars().next().expect("非空切片必有字符");
            if url_stop_char(c) {
                break;
            }
            end += c.len_utf8();
        }
        let url = &text[start..end];
        let line = line_of(text, start);
        if !urls.iter().any(|u| u.line == line && u.url == url) {
            urls.push(FoundUrl {
                url: url.to_string(),
                line,
            });
        }
    }

    urls
}

struct FoundImage {
    alt: String,
    src: String,
    line: usize,
}

fn extract_images(text: &str) -> Vec<FoundImage> {
    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut images = Vec::new();
    let mut i = 0;

    while i < len {
        if bytes[i] == b'!' && i + 1 < len && bytes[i + 1] == b'[' {
            let mut j = i + 2;
            let mut bracket_depth = 1i32;
            while j < len && bytes[j] != b'\n' && bracket_depth > 0 {
                if bytes[j] == b'[' {
                    bracket_depth += 1;
                } else if bytes[j] == b']' {
                    bracket_depth -= 1;
                }
                j += 1;
            }
            if bracket_depth == 0 && j < len && bytes[j] == b'(' {
                let alt = text[i + 2..j - 1].to_string();
                let mut k = j + 1;
                let mut paren_depth = 1i32;
                while k < len && bytes[k] != b'\n' && paren_depth > 0 {
                    if bytes[k] == b'(' {
                        paren_depth += 1;
                    } else if bytes[k] == b')' {
                        paren_depth -= 1;
                    }
                    k += 1;
                }
                if paren_depth == 0 {
                    let inner = text[j + 1..k - 1].trim();
                    let src = if let Some(rest) = inner.strip_prefix('<') {
                        rest.find('>')
                            .map_or_else(|| inner.to_string(), |close| rest[..close].to_string())
                    } else {
                        re_img_title()
                            .captures(inner)
                            .and_then(|caps| caps.get(1))
                            .map_or_else(|| inner.to_string(), |m| m.as_str().trim().to_string())
                    };
                    if !src.is_empty() {
                        images.push(FoundImage {
                            alt: alt.clone(),
                            src,
                            line: line_of(text, i),
                        });
                    }
                    i = k;
                    continue;
                }
            }
        }
        i += 1;
    }

    for m in re_html_img().captures_iter(text) {
        let Some(full) = m.get(0) else {
            continue;
        };
        let attrs = m.get(1).map_or("", |g| g.as_str());
        let src = re_img_src()
            .captures(attrs)
            .and_then(|caps| {
                caps.get(1)
                    .or_else(|| caps.get(2))
                    .or_else(|| caps.get(3))
                    .map(|g| g.as_str().trim().to_string())
            })
            .unwrap_or_default();
        if src.is_empty() {
            continue;
        }
        let alt = re_img_alt()
            .captures(attrs)
            .and_then(|caps| {
                caps.get(1)
                    .or_else(|| caps.get(2))
                    .or_else(|| caps.get(3))
                    .map(|g| g.as_str().to_string())
            })
            .unwrap_or_default();
        images.push(FoundImage {
            alt,
            src,
            line: line_of(text, full.start()),
        });
    }

    images
}

fn is_remote_or_data_image(src: &str) -> bool {
    let lower = src.to_lowercase();
    lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("data:")
        || lower.starts_with("//")
}

pub fn lint_cubk_text(
    markdown: &str,
    mode: &str,
    base_dir: Option<&Path>,
) -> Result<LintResult, InvalidMode> {
    if !is_valid_mode(mode) {
        return Err(InvalidMode(mode.to_string()));
    }

    let normalized = markdown.replace("\r\n", "\n");
    let raw_lines: Vec<&str> = normalized.split('\n').collect();
    let code_stripped = strip_code_and_comments(&normalized, mode);
    let masked = preprocess_markdown(&normalized, mode);
    let masked_lines: Vec<&str> = masked.split('\n').collect();

    let mut errors: Vec<Issue> = Vec::new();
    let mut warnings: Vec<Issue> = Vec::new();
    let mut error_not_but_spans: Vec<(usize, usize, usize)> = Vec::new();

    for (i, line) in masked_lines.iter().enumerate() {
        let raw_line = raw_lines.get(i).copied().unwrap_or("");
        let excerpt = excerpt_of(raw_line);

        if mode != "doc" {
            let punct_re = if mode == "tech" {
                re_punct_tech()
            } else {
                re_punct()
            };
            for m in punct_re.find_iter(line) {
                errors.push(Issue {
                    rule_id: "ban-punct".to_string(),
                    line: i + 1,
                    matched: m.as_str().trim().to_string(),
                    message: "禁用标点或二次元卖萌括号（—— / …… / 「」 / （笑） / （恼）等）"
                        .to_string(),
                    excerpt: excerpt.clone(),
                });
            }
        } else {
            for m in re_punct().find_iter(line) {
                errors.push(Issue {
                    rule_id: "ban-punct".to_string(),
                    line: i + 1,
                    matched: m.as_str().trim().to_string(),
                    message: "禁用标点或二次元卖萌括号（—— / …… / 「」 / （笑） / （恼）等）"
                        .to_string(),
                    excerpt: excerpt.clone(),
                });
            }
        }

        if !is_single_emoji_line(raw_line) {
            for (idx, c) in line.char_indices() {
                if EMOJI_CHARS.contains(&c) {
                    let _ = idx;
                    errors.push(Issue {
                        rule_id: "ban-emoji".to_string(),
                        line: i + 1,
                        matched: c.to_string(),
                        message: "禁用装饰性或鬼畜咆哮 Emoji".to_string(),
                        excerpt: excerpt.clone(),
                    });
                }
            }
        }

        if mode != "tech" {
            for (start, end) in find_not_but(line, true) {
                errors.push(Issue {
                    rule_id: "ban-not-but".to_string(),
                    line: i + 1,
                    matched: line[start..end].trim().to_string(),
                    message: "AI 经典升华对照壳（这不是……，而是……），删掉否定半句直接下判断"
                        .to_string(),
                    excerpt: excerpt.clone(),
                });
                error_not_but_spans.push((i, start, end));
            }
        }

        for m in re_ai_cliche().find_iter(line) {
            errors.push(Issue {
                rule_id: "ban-ai-cliche".to_string(),
                line: i + 1,
                matched: m.as_str().trim().to_string(),
                message: "AI / 公关 / 大厂八股禁词".to_string(),
                excerpt: excerpt.clone(),
            });
        }

        for (start, end) in find_cyber_slop(line) {
            errors.push(Issue {
                rule_id: "ban-cyber-slop".to_string(),
                line: i + 1,
                matched: line[start..end].trim().to_string(),
                message: "Gemini 高频味精词（赛博xxx），直接写具体对象".to_string(),
                excerpt: excerpt.clone(),
            });
        }

        if mode != "doc" {
            for m in re_storyteller().find_iter(line) {
                errors.push(Issue {
                    rule_id: "ban-storyteller-boomer".to_string(),
                    line: i + 1,
                    matched: m.as_str().trim().to_string(),
                    message: "中登评书 / 报幕腔 / 网文油腻词，换成 19 岁 CS 生直球口语".to_string(),
                    excerpt: excerpt.clone(),
                });
            }
            for (start, end) in find_slang_syntax(line) {
                errors.push(Issue {
                    rule_id: "ban-slang-syntax".to_string(),
                    line: i + 1,
                    matched: line[start..end].trim().to_string(),
                    message: "`死老冯` 只能作定语修饰具体垃圾软件/物件，不可放句首当独立感叹词"
                        .to_string(),
                    excerpt: excerpt.clone(),
                });
            }
            for m in re_fig_caption().find_iter(line) {
                errors.push(Issue {
                    rule_id: "ban-ai-fig-caption".to_string(),
                    line: i + 1,
                    matched: m.as_str().trim().to_string(),
                    message:
                        "禁用 AI/教科书式图注引导（如图所示 / 如下图所示 / 见下图 / 图1：），改紧邻极短冷面 `> 图注` 或裸砸"
                            .to_string(),
                    excerpt: excerpt.clone(),
                });
            }
        }
    }

    let mut heading_count = 0usize;
    let mut roar_heading_count = 0usize;
    let mut exclaim_count = 0usize;
    let mut profanity_count = 0usize;
    let mut flavor_count = 0usize;
    let mut body_chunks: Vec<&str> = Vec::new();

    for (i, line) in masked_lines.iter().enumerate() {
        let raw_line = raw_lines.get(i).copied().unwrap_or("");
        let excerpt = excerpt_of(raw_line);

        let heading_caps = re_heading().captures(line);
        let is_heading = heading_caps.is_some();
        if let Some(caps) = heading_caps {
            heading_count += 1;
            let level = caps.get(1).map_or(0, |m| m.as_str().len());
            let heading_text = caps.get(2).map_or("", |m| m.as_str());
            if mode != "doc" && (heading_text.contains('！') || heading_text.contains('!')) {
                roar_heading_count += 1;
                warnings.push(Issue {
                    rule_id: "warn-roar-heading".to_string(),
                    line: i + 1,
                    matched: heading_text.trim().chars().take(60).collect(),
                    message: "标题含感叹号（真迹 0/312 标题含叹号），建议改冷面陈述标题"
                        .to_string(),
                    excerpt: excerpt.clone(),
                });
            }
            if mode == "banter" && level == 2 {
                warnings.push(Issue {
                    rule_id: "warn-banter-heading".to_string(),
                    line: i + 1,
                    matched: caps
                        .get(0)
                        .map_or("", |m| m.as_str())
                        .trim()
                        .chars()
                        .take(60)
                        .collect(),
                    message: "banter 短动态模式不建议使用 `##` 二级标题".to_string(),
                    excerpt: excerpt.clone(),
                });
            }
        }

        if !is_heading {
            body_chunks.push(line);
            exclaim_count += count_exclaims(line);
            profanity_count += re_profanity().find_iter(line).count();
        }

        if mode != "doc" {
            flavor_count += re_flavor().find_iter(line).count();
        }

        if mode == "tech" {
            for m in line.match_indices("——") {
                let _ = m;
                warnings.push(Issue {
                    rule_id: "warn-emdash".to_string(),
                    line: i + 1,
                    matched: "——".to_string(),
                    message: "tech 模式下破折号 —— 降级提示（个人口吻建议改逗号或括号）"
                        .to_string(),
                    excerpt: excerpt.clone(),
                });
            }
        }

        if mode != "tech" && mode != "doc" {
            for m in line.match_indices("方法论") {
                let _ = m;
                warnings.push(Issue {
                    rule_id: "warn-methodology".to_string(),
                    line: i + 1,
                    matched: "方法论".to_string(),
                    message: "出现「方法论」，非技术报告语境下偏大厂/学术腔，建议改具体说法"
                        .to_string(),
                    excerpt: excerpt.clone(),
                });
            }
        }

        if mode != "doc" {
            for (start, end) in find_not_but(line, false) {
                let covered = error_not_but_spans
                    .iter()
                    .any(|(li, idx, len)| *li == i && start <= *idx && end >= idx + len);
                if covered {
                    continue;
                }
                warnings.push(Issue {
                    rule_id: "warn-not-but".to_string(),
                    line: i + 1,
                    matched: line[start..end].trim().to_string(),
                    message: "出现「不是/并非…而是…」对照结构（确认是否属必要技术事实纠偏）"
                        .to_string(),
                    excerpt: excerpt.clone(),
                });
            }

            for (idx, _) in line.match_indices("老子") {
                let _ = idx;
                warnings.push(Issue {
                    rule_id: "warn-fake-pronoun".to_string(),
                    line: i + 1,
                    matched: "老子".to_string(),
                    message: "全库 0 次「老子」，疑似贴吧大哥串台；建议改用 `笔者` 或 `我`"
                        .to_string(),
                    excerpt: excerpt.clone(),
                });
            }

            for m in re_llm_transition().find_iter(line) {
                warnings.push(Issue {
                    rule_id: "warn-llm-transition".to_string(),
                    line: i + 1,
                    matched: m.as_str().to_string(),
                    message: "命中全库 0 次的软 LLM 过渡/报幕壳，建议删掉直接甩事实".to_string(),
                    excerpt: excerpt.clone(),
                });
            }

            for sentence in line.split(['。', '！', '？', '!', '?']) {
                let de_count = sentence.matches("的、").count();
                if de_count >= 5 {
                    warnings.push(Issue {
                        rule_id: "warn-parallel-rant".to_string(),
                        line: i + 1,
                        matched: format!("{de_count} 个「的、」排比"),
                        message: "单句出现连续 >= 5 个「的、」长定语排比总结，疑似鬼畜结辩腔"
                            .to_string(),
                        excerpt: excerpt.clone(),
                    });
                }
            }

            if !re_jiahao_context().is_match(line) {
                for m in re_banned_meme().find_iter(line) {
                    warnings.push(Issue {
                        rule_id: "warn-banned-meme".to_string(),
                        line: i + 1,
                        matched: m.as_str().to_string(),
                        message: "「嘉豪」为作者亲口呼吁废除的烂梗（非批评该词时请勿使用）"
                            .to_string(),
                        excerpt: excerpt.clone(),
                    });
                }
            }

            for m in re_copied_trope().find_iter(line) {
                warnings.push(Issue {
                    rule_id: "warn-copied-trope".to_string(),
                    line: i + 1,
                    matched: m.as_str().trim().to_string(),
                    message: "疑似照抄原站或 README 单篇一次性名场面（反同质化：请紧贴当前靶子技术死穴现造新比喻）".to_string(),
                    excerpt: excerpt.clone(),
                });
            }

            for m in re_boomer_trope().find_iter(line) {
                warnings.push(Issue {
                    rule_id: "warn-boomer-trope".to_string(),
                    line: i + 1,
                    matched: m.as_str().to_string(),
                    message: "命中全库 0 次的文青/公知老登历史艺术掉书袋典故，建议改用 19 岁工科生计算机/日常荒诞比喻".to_string(),
                    excerpt: excerpt.clone(),
                });
            }
        }
    }

    let body_text = body_chunks.join("\n");
    let word_count = count_words_and_cjk(&body_text);
    let cjk_count = count_cjk(&body_text);
    let exclaim_per_1k = if word_count > 0 {
        round2((exclaim_count as f64 * 1000.0) / word_count as f64)
    } else {
        0.0
    };
    let profanity_per_1k = if word_count > 0 {
        round2((profanity_count as f64 * 1000.0) / word_count as f64)
    } else {
        0.0
    };
    let flavor_per_1k = if cjk_count > 0 {
        round2((flavor_count as f64 * 1000.0) / cjk_count as f64)
    } else {
        0.0
    };

    if mode != "doc" && word_count >= 300 {
        let threshold = if mode == "critique" { 1.0 } else { 0.5 };
        if exclaim_per_1k > threshold {
            warnings.push(Issue {
                rule_id: "warn-exclaim-temp".to_string(),
                line: 1,
                matched: format!(
                    "{exclaim_count} 个叹号 / {word_count} 字 ({exclaim_per_1k}/千字)"
                ),
                message: format!(
                    "{mode} 模式感叹号密度超阈值（>{threshold}/千字），注意保持冷面标点反差"
                ),
                excerpt: String::new(),
            });
        }
    }

    if (mode == "tech" || mode == "readme") && word_count >= 300 && profanity_per_1k > 1.0 {
        warnings.push(Issue {
            rule_id: "warn-mode-profanity".to_string(),
            line: 1,
            matched: format!(
                "{profanity_count} 次粗口 / {word_count} 字 ({profanity_per_1k}/千字)"
            ),
            message: format!("{mode} 模式重粗口密度过高（>1.0/千字），容易和锐评体裁串味"),
            excerpt: String::new(),
        });
    }

    let non_quoted_for_urls = mask_with_regex(&code_stripped, re_blockquote());
    let found_urls = if mode != "doc" {
        extract_urls(&non_quoted_for_urls)
    } else {
        Vec::new()
    };
    let found_images = extract_images(&non_quoted_for_urls);
    let image_count = found_images.len();
    let link_count = found_urls.len();
    let link_per_1k = if cjk_count > 0 {
        round2((link_count as f64 * 1000.0) / cjk_count as f64)
    } else {
        0.0
    };

    if mode != "doc" {
        for img in &found_images {
            let img_excerpt = raw_lines
                .get(img.line.saturating_sub(1))
                .copied()
                .unwrap_or("")
                .trim()
                .chars()
                .take(90)
                .collect::<String>();
            if !is_remote_or_data_image(&img.src) {
                let clean_src = safe_decode(img.src.split(['?', '#']).next().unwrap_or(""));
                let resolved = resolve_image_path(base_dir, &clean_src);
                let ok = std::fs::metadata(&resolved)
                    .map(|meta| meta.is_file() && meta.len() >= 100)
                    .unwrap_or(false);
                if !ok {
                    errors.push(Issue {
                        rule_id: "ban-broken-local-image".to_string(),
                        line: img.line,
                        matched: img.src.clone(),
                        message: "本地图片不存在或体积过小（<100 bytes），禁止死图占位".to_string(),
                        excerpt: img_excerpt.clone(),
                    });
                }
            }

            let trimmed_alt = img.alt.trim();
            if trimmed_alt.chars().count() > 12 || re_seo_alt().is_match(trimmed_alt) {
                warnings.push(Issue {
                    rule_id: "warn-seo-image-alt".to_string(),
                    line: img.line,
                    matched: trimmed_alt.chars().take(40).collect(),
                    message: "真迹图片 alt 仅写 `1`/`Image`/`alt text`，勿写 SEO 描述性 alt"
                        .to_string(),
                    excerpt: img_excerpt,
                });
            }
        }
    }

    if mode == "critique" {
        let first_para_idx = masked_lines.iter().position(|l| {
            !l.trim().is_empty() && !l.trim_start_matches([' ', '\t']).starts_with('#')
        });
        if let Some(idx) = first_para_idx {
            let first_para = masked_lines[idx];
            let hit_groups = [
                re_model_group_1(),
                re_model_group_2(),
                re_model_group_3(),
                re_model_group_4(),
                re_model_group_5(),
            ]
            .iter()
            .filter(|re| re.is_match(first_para))
            .count();
            if hit_groups >= 3 {
                warnings.push(Issue {
                    rule_id: "warn-opening-slang-pileup".to_string(),
                    line: idx + 1,
                    matched: format!("首段同时堆砌 {hit_groups} 家模型外号"),
                    message:
                        "开篇首段扎堆点名多家无关 AI 模型外号报菜名，请仅保留当前讨论实际涉及的对象"
                            .to_string(),
                    excerpt: raw_lines
                        .get(idx)
                        .copied()
                        .unwrap_or("")
                        .trim()
                        .chars()
                        .take(90)
                        .collect(),
                });
            }
        }
    }

    if mode == "critique" && cjk_count >= 800 {
        if flavor_count < 6 || flavor_per_1k < 3.5 || link_per_1k < 4.0 {
            let mut reasons = Vec::new();
            if flavor_count < 6 {
                reasons.push(format!("口癖 {flavor_count} 次 (<6)"));
            }
            if flavor_per_1k < 3.5 {
                reasons.push(format!("口癖密度 {flavor_per_1k}/千汉字 (<3.5)"));
            }
            if link_per_1k < 4.0 {
                reasons.push(format!("超链密度 {link_per_1k}/千汉字 (<4)"));
            }
            warnings.push(Issue {
                rule_id: "warn-low-flavor".to_string(),
                line: 1,
                matched: reasons.join("，"),
                message: "锐评口癖或歪楼梗浓度过轻，疑似滑回干瘪源码审计报告".to_string(),
                excerpt: String::new(),
            });
        }
        if cjk_count >= 1000 && image_count == 0 {
            warnings.push(Issue {
                rule_id: "warn-no-meme-image".to_string(),
                line: 1,
                matched: format!("0 张配图 / {cjk_count} 汉字"),
                message: "锐评长文未插入任何梗图或处刑配图，建议调用 `cargo meme search` 挑选 3~5 张先进梗图".to_string(),
                excerpt: String::new(),
            });
        }
    }

    if mode != "doc" {
        for found in &found_urls {
            let lower_raw = found.url.to_lowercase();
            let lower_decoded = safe_decode(&found.url).to_lowercase();
            if let Some(hit) = COPIED_MEME_URLS
                .iter()
                .find(|needle| lower_raw.contains(*needle) || lower_decoded.contains(*needle))
            {
                let _ = hit;
                warnings.push(Issue {
                    rule_id: "warn-copied-meme-link".to_string(),
                    line: found.line,
                    matched: found.url.clone(),
                    message: "疑似照搬示例/旧文梗链，建议贴靶现造或裸写".to_string(),
                    excerpt: raw_lines
                        .get(found.line.saturating_sub(1))
                        .copied()
                        .unwrap_or("")
                        .trim()
                        .chars()
                        .take(90)
                        .collect(),
                });
            }
        }
    }

    let stats = LintStats {
        word_count,
        cjk_count,
        exclaim_count,
        exclaim_per_1k,
        profanity_count,
        profanity_per_1k,
        flavor_count,
        flavor_per_1k,
        link_count,
        link_per_1k,
        image_count,
        heading_count,
        roar_heading_count,
    };

    Ok(LintResult {
        mode: mode.to_string(),
        pass: errors.is_empty(),
        errors,
        warnings,
        stats,
    })
}

fn resolve_image_path(base_dir: Option<&Path>, clean_src: &str) -> PathBuf {
    let src = Path::new(clean_src);
    if src.is_absolute() {
        return src.to_path_buf();
    }
    match base_dir {
        Some(base) => base.join(src),
        None => std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(src),
    }
}

pub fn format_lint_report(result: &LintResult, file_label: &str) -> String {
    let status = if result.pass { "PASS" } else { "FAIL" };
    let mut out = format!(
        "[{status}] {file_label} (mode={}, {} errors, {} warnings)\n",
        result.mode,
        result.errors.len(),
        result.warnings.len()
    );

    if !result.errors.is_empty() {
        out.push_str(&format!("\n[ERROR] ({})\n", result.errors.len()));
        for issue in &result.errors {
            out.push_str(&format!(
                "  - L{} [{}] {}\n      {}\n",
                issue.line, issue.rule_id, issue.matched, issue.message
            ));
        }
    }
    if !result.warnings.is_empty() {
        out.push_str(&format!("\n[WARN] ({})\n", result.warnings.len()));
        for issue in &result.warnings {
            out.push_str(&format!(
                "  - L{} [{}] {}\n      {}\n",
                issue.line, issue.rule_id, issue.matched, issue.message
            ));
        }
    }
    out
}
