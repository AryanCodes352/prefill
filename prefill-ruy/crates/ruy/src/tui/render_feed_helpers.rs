use ratatui::Frame;
use ratatui::layout::{Alignment, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::tui::app::AppState;
use crate::tui::theme::active_theme;

pub(super) fn render_scrollbar(
    frame: &mut Frame<'_>,
    area: Rect,
    scroll_y: u16,
    max_scroll: u16,
    total_rows: u16,
) {
    let t = active_theme();
    let h = area.height as usize;
    if h == 0 || max_scroll == 0 {
        return;
    }
    let thumb_h = ((h * h) / (total_rows.max(1) as usize)).clamp(1, h);
    let track_span = h.saturating_sub(thumb_h);
    let thumb_top = if track_span == 0 {
        0
    } else {
        ((scroll_y as usize) * track_span) / (max_scroll as usize)
    };
    let lines: Vec<Line<'static>> = (0..h)
        .map(|row| {
            if row >= thumb_top && row < thumb_top + thumb_h {
                Line::from(Span::styled("┃", Style::new().fg(t.border_active)))
            } else {
                Line::from(Span::raw(" "))
            }
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), area);
}

pub(super) fn render_welcome(frame: &mut Frame<'_>, area: Rect, app: &AppState) {
    let t = active_theme();
    let mut lines = Vec::new();
    let content_height: u16 = 6;
    let top_pad = area.height.saturating_sub(content_height) / 2;
    for _ in 0..top_pad {
        lines.push(Line::default());
    }

    lines.push(Line::from(vec![
        Span::styled("ruy", t.bold_primary()),
        Span::styled("  ·  ", t.dim_style()),
        Span::styled(
            format!("{}/{}", app.provider, app.model),
            t.secondary_style(),
        ),
        Span::styled("  ·  ", t.dim_style()),
        Span::styled(app.workspace_name.clone(), t.dim_style()),
    ]));
    lines.push(Line::default());
    lines.push(Line::from(Span::styled(
        "^P palette  ·  /theme  ·  /provider  ·  /model  ·  /copy",
        t.dim_style(),
    )));
    lines.push(Line::from(Span::styled(
        "Enter send  ·  Alt+Enter newline  ·  Shift+Tab reasoning  ·  ^O tools",
        t.dim_style(),
    )));

    let widget = Paragraph::new(lines)
        .style(Style::new().bg(t.bg_canvas))
        .alignment(Alignment::Center);
    frame.render_widget(widget, area);
}

/// Counts visual rows matching `Paragraph::wrap(Wrap { trim: false })` word-wrapping.
pub(super) fn count_word_wrapped_lines(lines: &[Line<'_>], width: usize) -> u16 {
    let w = width.max(1);
    let mut total = 0usize;
    for line in lines {
        let text: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
        if text.is_empty() {
            total += 1;
            continue;
        }
        let mut rows = 1usize;
        let mut col = 0usize;
        for token in text.split_inclusive(char::is_whitespace) {
            let len = token.chars().count();
            if col > 0 && col + len > w {
                rows += 1;
                col = 0;
            }
            if len > w {
                rows += (len - 1) / w;
                col = len % w;
            } else {
                col += len;
            }
        }
        total = total.saturating_add(rows);
    }
    u16::try_from(total).unwrap_or(u16::MAX)
}

pub(super) fn truncate_chars(text: &str, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}

pub(super) fn wrap_plain_lines(text: &str, width: usize) -> Vec<String> {
    let mut out = Vec::new();
    for raw in text.lines() {
        if raw.is_empty() {
            out.push(String::new());
            continue;
        }
        let mut current = String::new();
        let mut count = 0usize;
        for ch in raw.chars() {
            if count >= width {
                out.push(std::mem::take(&mut current));
                count = 0;
            }
            current.push(ch);
            count += 1;
        }
        out.push(current);
    }
    if out.is_empty() {
        out.push(String::new());
    }
    out
}
