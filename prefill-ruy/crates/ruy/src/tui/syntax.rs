use ratatui::style::{Modifier, Style};
use ratatui::text::Span;

use crate::tui::theme::active_theme;

#[derive(Clone, Copy)]
struct SynStyles {
    base: Style,
    kw: Style,
    str_: Style,
    cmt: Style,
    typ: Style,
    num: Style,
    func: Style,
    meta: Style,
}

fn syn_styles() -> SynStyles {
    let t = active_theme();
    SynStyles {
        base: Style::new().fg(t.code_text).bg(t.bg_code),
        kw: Style::new().fg(t.syn_keyword).bg(t.bg_code),
        str_: Style::new().fg(t.syn_string).bg(t.bg_code),
        cmt: Style::new()
            .fg(t.syn_comment)
            .bg(t.bg_code)
            .add_modifier(Modifier::ITALIC),
        typ: Style::new().fg(t.syn_type).bg(t.bg_code),
        num: Style::new().fg(t.syn_number).bg(t.bg_code),
        func: Style::new().fg(t.syn_func).bg(t.bg_code),
        meta: Style::new().fg(t.syn_meta).bg(t.bg_code),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Lang {
    Rust,
    Python,
    JsTs,
    Go,
    CLike,
    Shell,
    Json,
    Sql,
    Diff,
    TomlYaml,
    Generic,
}

fn detect_lang(tag: &str) -> Lang {
    match tag.trim().to_ascii_lowercase().as_str() {
        "rs" | "rust" => Lang::Rust,
        "py" | "python" => Lang::Python,
        "js" | "jsx" | "ts" | "tsx" | "javascript" | "typescript" => Lang::JsTs,
        "go" | "golang" => Lang::Go,
        "c" | "h" | "cpp" | "cc" | "cxx" | "hpp" | "java" | "cs" | "swift" | "kt" => Lang::CLike,
        "sh" | "bash" | "zsh" | "shell" => Lang::Shell,
        "json" | "jsonc" => Lang::Json,
        "sql" => Lang::Sql,
        "diff" | "patch" => Lang::Diff,
        "toml" | "yaml" | "yml" => Lang::TomlYaml,
        _ => Lang::Generic,
    }
}

/// Highlights a single line of code inside a fenced code block using calm, zero-dep lexing.
pub fn highlight_code_line(line: &str, lang_tag: &str) -> Vec<Span<'static>> {
    let st = syn_styles();
    let lang = detect_lang(lang_tag);
    if lang == Lang::Diff {
        return highlight_diff_line(line, st);
    }
    if line.is_empty() {
        return vec![Span::styled(String::new(), st.base)];
    }

    let bytes = line.as_bytes();
    let mut spans = Vec::new();
    let mut i = 0;
    let mut plain_start = 0;

    while i < bytes.len() {
        let rest = &line[i..];

        // Line comments: //, #, -- (SQL)
        if is_line_comment(rest, lang) {
            flush_plain(&mut spans, line, plain_start, i, st.base);
            spans.push(Span::styled(rest.to_string(), st.cmt));
            return spans;
        }

        // Inline block comment /* ... */
        if rest.starts_with("/*") {
            flush_plain(&mut spans, line, plain_start, i, st.base);
            let end = rest.find("*/").map_or(line.len(), |rel| i + rel + 2);
            spans.push(Span::styled(line[i..end].to_string(), st.cmt));
            i = end;
            plain_start = i;
            continue;
        }

        // Rust attributes (#[...]) or Python/TS decorators (@name)
        if (lang == Lang::Rust && (rest.starts_with("#[") || rest.starts_with("#![")))
            || (matches!(lang, Lang::Python | Lang::JsTs | Lang::CLike) && rest.starts_with('@'))
        {
            flush_plain(&mut spans, line, plain_start, i, st.base);
            let end = if rest.starts_with('#') {
                rest.find(']').map_or(line.len(), |rel| i + rel + 1)
            } else {
                i + 1 + ident_len(&rest[1..])
            };
            spans.push(Span::styled(line[i..end].to_string(), st.meta));
            i = end;
            plain_start = i;
            continue;
        }

        // Strings: "...", '...', `...`
        let b = bytes[i];
        if b == b'"' || b == b'`' || (b == b'\'' && !is_rust_lifetime(rest, lang)) {
            flush_plain(&mut spans, line, plain_start, i, st.base);
            let end = scan_string(bytes, i, b);
            let style = if lang == Lang::Json && is_json_key(&line[end..]) {
                st.typ
            } else {
                st.str_
            };
            spans.push(Span::styled(line[i..end].to_string(), style));
            i = end;
            plain_start = i;
            continue;
        }

        // Numbers (standalone, not part of an identifier)
        if b.is_ascii_digit() && (i == 0 || !is_ident_char(bytes[i - 1])) {
            flush_plain(&mut spans, line, plain_start, i, st.base);
            let end = scan_number(bytes, i);
            spans.push(Span::styled(line[i..end].to_string(), st.num));
            i = end;
            plain_start = i;
            continue;
        }

        // Identifiers / keywords / types / function calls
        if b.is_ascii_alphabetic() || b == b'_' {
            let len = ident_len(rest);
            let word = &line[i..i + len];
            let next_non_ws = line[i + len..].trim_start().as_bytes().first().copied();
            if let Some(style) = classify_ident(word, lang, next_non_ws, st) {
                flush_plain(&mut spans, line, plain_start, i, st.base);
                spans.push(Span::styled(word.to_string(), style));
                i += len;
                plain_start = i;
                continue;
            }
            i += len;
            continue;
        }

        i += next_char_len(rest);
    }

    flush_plain(&mut spans, line, plain_start, line.len(), st.base);
    spans
}

fn highlight_diff_line(line: &str, st: SynStyles) -> Vec<Span<'static>> {
    let t = active_theme();
    let style = if line.starts_with("@@") {
        st.meta
    } else if line.starts_with('+') && !line.starts_with("+++") {
        Style::new().fg(t.status_ok).bg(t.bg_code)
    } else if line.starts_with('-') && !line.starts_with("---") {
        Style::new().fg(t.status_err).bg(t.bg_code)
    } else {
        st.base
    };
    vec![Span::styled(line.to_string(), style)]
}

fn is_line_comment(rest: &str, lang: Lang) -> bool {
    if rest.starts_with("//") {
        return !matches!(
            lang,
            Lang::Python | Lang::Shell | Lang::TomlYaml | Lang::Sql
        );
    }
    if rest.starts_with('#') {
        return matches!(lang, Lang::Python | Lang::Shell | Lang::TomlYaml);
    }
    if rest.starts_with("--") {
        return lang == Lang::Sql;
    }
    false
}

fn is_rust_lifetime(rest: &str, lang: Lang) -> bool {
    if lang != Lang::Rust || !rest.starts_with('\'') {
        return false;
    }
    let after = &rest[1..];
    // `'a` without closing `'` right after 1 char is a lifetime, not a char literal.
    let mut chars = after.chars();
    match (chars.next(), chars.next()) {
        (Some('\\'), _) => false,
        (Some(_), Some('\'')) => false,
        (Some(c), _) if c.is_ascii_alphabetic() || c == '_' => true,
        _ => false,
    }
}

fn is_json_key(after_string: &str) -> bool {
    after_string.trim_start().starts_with(':')
}

fn scan_string(bytes: &[u8], start: usize, quote: u8) -> usize {
    let mut i = start + 1;
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 1 < bytes.len() {
            i += 2;
            continue;
        }
        if bytes[i] == quote {
            return i + 1;
        }
        i += 1;
    }
    bytes.len()
}

fn scan_number(bytes: &[u8], start: usize) -> usize {
    let mut i = start + 1;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_alphanumeric() || b == b'_' || b == b'.' {
            i += 1;
        } else {
            break;
        }
    }
    i
}

fn ident_len(s: &str) -> usize {
    s.bytes().take_while(|&b| is_ident_char(b)).count()
}

fn is_ident_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn next_char_len(s: &str) -> usize {
    s.chars().next().map_or(1, char::len_utf8)
}

fn flush_plain(spans: &mut Vec<Span<'static>>, line: &str, start: usize, end: usize, base: Style) {
    if start < end {
        spans.push(Span::styled(line[start..end].to_string(), base));
    }
}

fn classify_ident(word: &str, lang: Lang, next_non_ws: Option<u8>, st: SynStyles) -> Option<Style> {
    if is_keyword(word, lang) {
        return Some(st.kw);
    }
    if matches!(
        word,
        "true" | "false" | "null" | "None" | "True" | "False" | "nil"
    ) {
        return Some(st.num);
    }
    if lang == Lang::TomlYaml && next_non_ws == Some(b':') {
        return Some(st.typ);
    }
    if next_non_ws == Some(b'(') || (lang == Lang::Rust && next_non_ws == Some(b'!')) {
        return Some(st.func);
    }
    if word.as_bytes().first().is_some_and(u8::is_ascii_uppercase)
        && word.bytes().any(|b| b.is_ascii_lowercase())
    {
        return Some(st.typ);
    }
    if is_builtin_type(word, lang) {
        return Some(st.typ);
    }
    None
}

const RUST_TYPES: &str =
    "bool char str usize isize u8 u16 u32 u64 u128 i8 i16 i32 i64 i128 f32 f64 self";
const GO_TYPES: &str = "string int int64 uint byte rune bool error any";
const JS_TYPES: &str = "string number boolean void any unknown never";

const RUST_KW: &str = "fn let mut pub struct enum impl trait for in while loop if else match \
    return use mod const static type where async await move ref break continue as crate super \
    unsafe dyn";
const PY_KW: &str = "def class if elif else for in while return import from as with try except \
    finally raise pass break continue lambda yield async await and or not is global nonlocal";
const JS_KW: &str = "function const let var return if else for while switch case break continue \
    import export from default class extends implements interface type new async await try catch \
    finally throw typeof in of";
const GO_KW: &str = "func package import var const type struct interface return if else for \
    range switch case default defer go chan select map break continue";
const SH_KW: &str = "if then else elif fi for in do done while case esac function export local \
    return exit set";
const SQL_KW: &str = "SELECT FROM WHERE JOIN LEFT RIGHT INNER ON GROUP BY ORDER LIMIT INSERT \
    INTO VALUES UPDATE SET DELETE CREATE TABLE INDEX AS AND OR NOT NULL DISTINCT HAVING";
const GENERIC_KW: &str = "fn def func function let const var return if else for while switch \
    case break continue struct class enum public private static void import include new try \
    catch throw";

fn word_in(list: &str, word: &str) -> bool {
    list.split_whitespace().any(|k| k == word)
}

fn is_builtin_type(word: &str, lang: Lang) -> bool {
    match lang {
        Lang::Rust => word_in(RUST_TYPES, word),
        Lang::Go => word_in(GO_TYPES, word),
        Lang::JsTs => word_in(JS_TYPES, word),
        _ => false,
    }
}

fn is_keyword(word: &str, lang: Lang) -> bool {
    match lang {
        Lang::Rust => word_in(RUST_KW, word),
        Lang::Python => word_in(PY_KW, word),
        Lang::JsTs => word_in(JS_KW, word),
        Lang::Go => word_in(GO_KW, word),
        Lang::Shell => word_in(SH_KW, word),
        Lang::Sql => word_in(SQL_KW, &word.to_ascii_uppercase()),
        Lang::CLike | Lang::Generic => word_in(GENERIC_KW, word),
        Lang::Json | Lang::TomlYaml | Lang::Diff => false,
    }
}
