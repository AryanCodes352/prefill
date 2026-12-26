use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};

use crate::tui::markdown_table::{is_table_row, is_table_separator, render_table};
use crate::tui::math::render_latex_math;
use crate::tui::syntax::highlight_code_line;
use crate::tui::theme::active_theme;

/// Renders Markdown (syntax-highlighted code, tables, LaTeX math, lists, headings, inline spans).
pub fn render_markdown(text: &str, max_width: usize) -> Vec<Line<'static>> {
    let t = active_theme();
    let code_border_style = Style::new().fg(t.border_dim);
    let code_header_style = Style::new().fg(t.text_dim);
    let math_style = Style::new().fg(t.math_fg);
    let bullet_style = Style::new().fg(t.text_dim);
    let quote_bar_style = Style::new().fg(t.border_dim);
    let quote_text_style = Style::new()
        .fg(t.text_secondary)
        .add_modifier(Modifier::ITALIC);
    let body_style = Style::new().fg(t.text_primary);
    let rule_style = Style::new().fg(t.border_dim);

    let raw_lines: Vec<&str> = text.lines().collect();
    let mut lines = Vec::new();
    let mut in_code_block = false;
    let mut code_lang = String::new();
    let mut in_math_block = false;
    let mut math_close = "$$";
    let mut i = 0;

    while i < raw_lines.len() {
        let raw = raw_lines[i];
        let trimmed = raw.trim_start();

        if let Some(rest) = trimmed.strip_prefix("```") {
            if in_code_block {
                lines.push(Line::from(Span::styled("╵", code_border_style)));
                in_code_block = false;
                code_lang.clear();
            } else {
                let lang = rest.trim();
                code_lang = lang.to_string();
                let label = if lang.is_empty() { "code" } else { lang };
                lines.push(Line::from(vec![
                    Span::styled("╷ ", code_border_style),
                    Span::styled(label.to_string(), code_header_style),
                ]));
                in_code_block = true;
            }
            i += 1;
            continue;
        }

        if in_code_block {
            let mut spans = vec![Span::styled("│ ", code_border_style)];
            spans.extend(highlight_code_line(raw, &code_lang));
            lines.push(Line::from(spans));
            i += 1;
            continue;
        }

        // Display math blocks: $$ ... $$ or \[ ... \]
        if in_math_block {
            if let Some(before) = trimmed.strip_suffix(math_close) {
                if !before.trim().is_empty() {
                    push_display_math(&mut lines, before, math_style);
                }
                in_math_block = false;
            } else if !trimmed.is_empty() {
                push_display_math(&mut lines, trimmed, math_style);
            }
            i += 1;
            continue;
        }
        if let Some((opened, close_delim, inline_expr)) = parse_display_math_open(trimmed) {
            if let Some(expr) = inline_expr {
                push_display_math(&mut lines, expr, math_style);
            } else if opened {
                in_math_block = true;
                math_close = close_delim;
            }
            i += 1;
            continue;
        }

        // GFM tables: header row + separator row + 0+ body rows
        if is_table_row(raw) && i + 1 < raw_lines.len() && is_table_separator(raw_lines[i + 1]) {
            let start = i;
            i += 2;
            while i < raw_lines.len() && is_table_row(raw_lines[i]) {
                i += 1;
            }
            lines.extend(render_table(&raw_lines[start..i], max_width));
            continue;
        }

        if is_horizontal_rule(trimmed) {
            lines.push(Line::from(Span::styled(
                "────────────────────────────",
                rule_style,
            )));
            i += 1;
            continue;
        }

        if let Some((style, heading)) = strip_heading(trimmed) {
            lines.push(Line::from(parse_inline_spans(heading, style)));
            i += 1;
            continue;
        }

        if let Some(quoted) = trimmed.strip_prefix("> ") {
            let mut spans = vec![Span::styled("│ ", quote_bar_style)];
            spans.extend(parse_inline_spans(quoted, quote_text_style));
            lines.push(Line::from(spans));
            i += 1;
            continue;
        }

        if let Some((indent, marker, content)) = strip_list_item(raw) {
            let mut spans = Vec::with_capacity(4);
            if !indent.is_empty() {
                spans.push(Span::raw(indent.to_string()));
            }
            spans.push(Span::styled(marker, bullet_style));
            spans.extend(parse_inline_spans(content, body_style));
            lines.push(Line::from(spans));
            i += 1;
            continue;
        }

        lines.push(Line::from(parse_inline_spans(raw, body_style)));
        i += 1;
    }

    if in_code_block {
        lines.push(Line::from(Span::styled("╵", code_border_style)));
    }

    if lines.is_empty() {
        lines.push(Line::default());
    }

    lines
}

fn push_display_math(lines: &mut Vec<Line<'static>>, expr: &str, style: Style) {
    let rendered = render_latex_math(expr);
    if !rendered.is_empty() {
        lines.push(Line::from(vec![
            Span::raw("  "),
            Span::styled(rendered, style),
        ]));
    }
}

fn parse_display_math_open(trimmed: &str) -> Option<(bool, &'static str, Option<&str>)> {
    if let Some(rest) = trimmed.strip_prefix("$$") {
        let rest = rest.trim();
        if let Some(expr) = rest.strip_suffix("$$") {
            return Some((false, "$$", Some(expr.trim())));
        }
        return Some((true, "$$", (!rest.is_empty()).then_some(rest)));
    }
    if let Some(rest) = trimmed.strip_prefix(r"\[") {
        let rest = rest.trim();
        if let Some(expr) = rest.strip_suffix(r"\]") {
            return Some((false, r"\]", Some(expr.trim())));
        }
        return Some((true, r"\]", (!rest.is_empty()).then_some(rest)));
    }
    None
}

fn is_horizontal_rule(trimmed: &str) -> bool {
    trimmed.len() >= 3
        && (trimmed.chars().all(|c| c == '-')
            || trimmed.chars().all(|c| c == '*')
            || trimmed.chars().all(|c| c == '_'))
}

fn strip_heading(trimmed: &str) -> Option<(Style, &str)> {
    let t = active_theme();
    let h1 = Style::new().fg(t.text_primary).add_modifier(Modifier::BOLD);
    let h3 = Style::new()
        .fg(t.text_secondary)
        .add_modifier(Modifier::BOLD);
    if let Some(h) = trimmed.strip_prefix("### ") {
        Some((h3, h))
    } else if let Some(h) = trimmed.strip_prefix("## ") {
        Some((h1, h))
    } else {
        trimmed.strip_prefix("# ").map(|h| (h1, h))
    }
}

fn strip_list_item(raw: &str) -> Option<(&str, String, &str)> {
    let indent_len = raw.len() - raw.trim_start().len();
    let indent = &raw[..indent_len];
    let rest = &raw[indent_len..];
    if let Some(content) = rest.strip_prefix("- ").or_else(|| rest.strip_prefix("* ")) {
        return Some((indent, "• ".to_string(), content));
    }
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    if digits > 0
        && rest.len() > digits + 1
        && rest.as_bytes()[digits] == b'.'
        && rest.as_bytes()[digits + 1] == b' '
    {
        let marker = format!("{}. ", &rest[..digits]);
        return Some((indent, marker, &rest[digits + 2..]));
    }
    None
}

pub(crate) fn parse_inline_spans(line: &str, base: Style) -> Vec<Span<'static>> {
    let t = active_theme();
    let inline_code_style = Style::new().fg(t.inline_code_fg).bg(t.bg_pill);
    let math_style = Style::new().fg(t.math_fg);
    let mut spans = Vec::new();
    let mut buf = String::new();
    let mut rest = line;
    let mut bold = false;
    let mut italic = false;

    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix('`')
            && let Some(end) = after.find('`')
        {
            flush_span(&mut spans, &mut buf, current_style(base, bold, italic));
            let code = &after[..end];
            let style = if bold {
                inline_code_style.add_modifier(Modifier::BOLD)
            } else {
                inline_code_style
            };
            spans.push(Span::styled(code.to_string(), style));
            rest = &after[end + 1..];
            continue;
        }

        // Inline LaTeX math: \(...\) or $...$ (ignoring currency like $100)
        if let Some((expr, next_rest)) = strip_inline_math(rest) {
            flush_span(&mut spans, &mut buf, current_style(base, bold, italic));
            spans.push(Span::styled(render_latex_math(expr), math_style));
            rest = next_rest;
            continue;
        }

        if let Some(after) = rest.strip_prefix("**")
            && (bold || after.contains("**"))
        {
            flush_span(&mut spans, &mut buf, current_style(base, bold, italic));
            bold = !bold;
            rest = after;
            continue;
        }

        if let Some(after) = rest.strip_prefix('*')
            && !after.starts_with('*')
            && (italic || after.contains('*'))
        {
            flush_span(&mut spans, &mut buf, current_style(base, bold, italic));
            italic = !italic;
            rest = after;
            continue;
        }

        let mut chars = rest.chars();
        if let Some(ch) = chars.next() {
            buf.push(ch);
            rest = chars.as_str();
        }
    }

    flush_span(&mut spans, &mut buf, current_style(base, bold, italic));
    if spans.is_empty() && !line.is_empty() {
        spans.push(Span::styled(line.to_string(), Style::new().fg(t.text_dim)));
    }
    spans
}

fn strip_inline_math(rest: &str) -> Option<(&str, &str)> {
    if let Some(after) = rest.strip_prefix(r"\(")
        && let Some(end) = after.find(r"\)")
    {
        return Some((&after[..end], &after[end + 2..]));
    }
    if let Some(after) = rest.strip_prefix('$')
        && !after.starts_with('$')
        && !after.starts_with(' ')
        && let Some(end) = after.find('$')
        && end > 0
    {
        let inner = &after[..end];
        if !inner.ends_with(' ') {
            return Some((inner, &after[end + 1..]));
        }
    }
    None
}

fn current_style(base: Style, bold: bool, italic: bool) -> Style {
    let mut style = base;
    if bold {
        style = style.add_modifier(Modifier::BOLD);
    }
    if italic {
        style = style.add_modifier(Modifier::ITALIC);
    }
    style
}

fn flush_span(spans: &mut Vec<Span<'static>>, buf: &mut String, style: Style) {
    if !buf.is_empty() {
        spans.push(Span::styled(std::mem::take(buf), style));
    }
}
