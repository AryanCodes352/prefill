use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Wrap};

use crate::tui::app::{AppState, FeedItem};
use crate::tui::markdown::render_markdown;
use crate::tui::render_feed_helpers::{
    count_word_wrapped_lines, render_scrollbar, render_welcome, truncate_chars,
};
use crate::tui::theme::{active_theme, format_duration, pixel_spinner, streaming_cursor};

const COMPACT_TOOL_MIN_RUN: usize = 3;

/// Renders either the quiet welcome screen or the scrollable conversation feed.
pub fn render_transcript(frame: &mut Frame<'_>, area: Rect, app: &AppState) {
    let t = active_theme();
    if app.feed.is_empty() && app.streaming_text.is_empty() && app.streaming_thinking.is_empty() {
        app.max_scroll.set(0);
        render_welcome(frame, area, app);
        return;
    }

    let content_w = area.width.saturating_sub(2).max(1);
    let mut lines: Vec<Line<'static>> = Vec::new();
    push_feed_items(&mut lines, app, content_w as usize);

    if !app.streaming_thinking.is_empty() {
        push_streaming_thinking(&mut lines, app);
    }

    let md_width = content_w.saturating_sub(2).max(16) as usize;
    if !app.streaming_text.is_empty() {
        lines.push(Line::default());
        let mut md = render_markdown(&app.streaming_text, md_width);
        let cursor = streaming_cursor(app.tick);
        if let Some(last) = md.last_mut() {
            last.spans.push(cursor);
        } else {
            md.push(Line::from(cursor));
        }
        for mut line in md {
            line.spans.insert(0, Span::raw("  "));
            lines.push(line);
        }
    } else if app.is_busy() && app.streaming_thinking.is_empty() {
        lines.push(Line::default());
        lines.push(Line::from(vec![
            Span::raw("  "),
            Span::styled(pixel_spinner(app.tick), Style::new().fg(t.status_warn)),
            Span::styled(" working…", t.dim_style()),
        ]));
    }

    lines.push(Line::default());

    let total_rows = count_word_wrapped_lines(&lines, content_w as usize);
    let max_scroll = total_rows.saturating_sub(area.height);
    app.max_scroll.set(max_scroll);

    let scroll_y = if app.auto_scroll {
        max_scroll
    } else {
        max_scroll.saturating_sub(app.scroll_offset.min(max_scroll))
    };

    let feed_area = Rect::new(area.x, area.y, content_w, area.height);
    let widget = Paragraph::new(lines)
        .style(Style::new().bg(t.bg_canvas))
        .wrap(Wrap { trim: false })
        .scroll((scroll_y, 0));
    frame.render_widget(widget, feed_area);

    if max_scroll > 0 && area.width >= 4 {
        render_scrollbar(
            frame,
            Rect::new(area.x + area.width - 1, area.y, 1, area.height),
            scroll_y,
            max_scroll,
            total_rows,
        );
    }
}

fn push_feed_items(lines: &mut Vec<Line<'static>>, app: &AppState, content_w: usize) {
    let mut i = 0;
    while i < app.feed.len() {
        if !app.show_all_tools && is_compactable_tool(&app.feed[i]) {
            let start = i;
            while i < app.feed.len() && is_compactable_tool(&app.feed[i]) {
                i += 1;
            }
            if i - start >= COMPACT_TOOL_MIN_RUN {
                push_compact_tool_group(lines, &app.feed[start..i]);
                continue;
            }
            for item in &app.feed[start..i] {
                push_feed_item(lines, item, app, content_w);
            }
            continue;
        }
        push_feed_item(lines, &app.feed[i], app, content_w);
        i += 1;
    }
}

fn is_compactable_tool(item: &FeedItem) -> bool {
    matches!(
        item,
        FeedItem::Tool {
            done: true,
            is_error: false,
            ..
        }
    )
}

fn push_compact_tool_group(lines: &mut Vec<Line<'static>>, items: &[FeedItem]) {
    let t = active_theme();
    let mut counts: Vec<(&str, usize)> = Vec::new();
    let mut total_ms: u64 = 0;
    for item in items {
        if let FeedItem::Tool {
            name, duration_ms, ..
        } = item
        {
            total_ms = total_ms.saturating_add(duration_ms.unwrap_or(0));
            if let Some((_, c)) = counts.iter_mut().find(|(n, _)| *n == name.as_str()) {
                *c += 1;
            } else {
                counts.push((name.as_str(), 1));
            }
        }
    }
    let summary = counts
        .iter()
        .map(|(name, n)| {
            if *n > 1 {
                format!("{name} ×{n}")
            } else {
                (*name).to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(", ");

    let mut spans = vec![
        Span::styled("  │ ", Style::new().fg(t.border_dim)),
        Span::styled("✓ ", Style::new().fg(t.status_ok)),
        Span::styled(format!("{} tools", items.len()), t.secondary_style()),
        Span::styled(format!("  ({summary})"), t.dim_style()),
    ];
    if total_ms > 0 {
        spans.push(Span::styled(
            format!("  {}", format_duration(total_ms)),
            t.dim_style(),
        ));
    }
    spans.push(Span::styled("  (^O)", t.dim_style()));
    lines.push(Line::from(spans));
}

fn push_feed_item(
    lines: &mut Vec<Line<'static>>,
    item: &FeedItem,
    app: &AppState,
    content_w: usize,
) {
    let t = active_theme();
    match item {
        FeedItem::User(text) => {
            lines.push(Line::default());
            for (i, part) in text.lines().enumerate() {
                let prefix = if i == 0 { "› " } else { "  " };
                let used = 4 + part.chars().count();
                let pad = content_w.saturating_sub(used);
                lines.push(Line::from(vec![
                    Span::styled("│ ", Style::new().fg(t.border_active).bg(t.bg_card)),
                    Span::styled(prefix, t.prompt_style().bg(t.bg_card)),
                    Span::styled(
                        part.to_string(),
                        Style::new().fg(t.text_primary).bg(t.bg_card),
                    ),
                    Span::styled(" ".repeat(pad), Style::new().bg(t.bg_card)),
                ]));
            }
        }
        FeedItem::Steer(text) => {
            let used = 12 + text.chars().count();
            let pad = content_w.saturating_sub(used);
            lines.push(Line::from(vec![
                Span::styled("│ ", Style::new().fg(t.border_steer).bg(t.bg_card)),
                Span::styled(" ↳ steer ", Style::new().fg(t.text_primary).bg(t.bg_pill)),
                Span::styled(
                    format!(" {text}"),
                    Style::new().fg(t.text_primary).bg(t.bg_card),
                ),
                Span::styled(" ".repeat(pad), Style::new().bg(t.bg_card)),
            ]));
        }
        FeedItem::Assistant(text) => {
            lines.push(Line::default());
            let md_width = content_w.saturating_sub(2).max(16);
            for mut line in render_markdown(text, md_width) {
                line.spans.insert(0, Span::raw("  "));
                lines.push(line);
            }
        }
        FeedItem::Thinking(text) => {
            if app.show_thinking {
                lines.push(Line::from(Span::styled("  ⌄ thought", t.think_style())));
                for part in text.lines() {
                    lines.push(Line::from(Span::styled(
                        format!("  ┊ {part}"),
                        t.think_style(),
                    )));
                }
            } else {
                let chars = text.chars().count();
                lines.push(Line::from(vec![
                    Span::styled("  › thought", t.dim_style()),
                    Span::styled(format!(" · {chars} chars  (^T)"), t.dim_style()),
                ]));
            }
        }
        FeedItem::Tool {
            name,
            done,
            is_error,
            preview,
            started_at,
            duration_ms,
            ..
        } => {
            let (badge, color) = if !done {
                (pixel_spinner(app.tick), t.status_warn)
            } else if *is_error {
                ("✗", t.status_err)
            } else {
                ("✓", t.status_ok)
            };
            let elapsed =
                duration_ms.or_else(|| started_at.map(|s| s.elapsed().as_millis() as u64));
            let mut spans = vec![
                Span::styled("  │ ", Style::new().fg(t.border_dim)),
                Span::styled(format!("{badge} "), Style::new().fg(color)),
                Span::styled(name.clone(), Style::new().fg(t.text_primary)),
            ];
            if !preview.is_empty() {
                let dur_len = elapsed.map_or(0, |ms| format_duration(ms).len() + 2);
                let budget = content_w.saturating_sub(6 + name.len() + 2 + dur_len);
                let clipped = truncate_chars(preview, budget);
                if !clipped.is_empty() {
                    spans.push(Span::styled(format!("  {clipped}"), t.secondary_style()));
                }
            }
            if let Some(ms) = elapsed {
                spans.push(Span::styled(
                    format!("  {}", format_duration(ms)),
                    t.dim_style(),
                ));
            }
            lines.push(Line::from(spans));
        }
        FeedItem::System(msg) => {
            for part in msg.lines() {
                lines.push(Line::from(vec![
                    Span::styled("  · ", t.dim_style()),
                    Span::styled(part.to_string(), t.secondary_style()),
                ]));
            }
        }
    }
}

fn push_streaming_thinking(lines: &mut Vec<Line<'static>>, app: &AppState) {
    let t = active_theme();
    let spin = pixel_spinner(app.tick);
    if app.show_thinking {
        lines.push(Line::from(Span::styled(
            format!("  {spin} thinking…"),
            t.secondary_style(),
        )));
        for part in app.streaming_thinking.lines() {
            lines.push(Line::from(Span::styled(
                format!("  ┊ {part}"),
                t.think_style(),
            )));
        }
    } else {
        let chars = app.streaming_thinking.chars().count();
        lines.push(Line::from(vec![
            Span::styled(format!("  {spin} thinking…"), t.secondary_style()),
            Span::styled(format!(" ({chars} chars · ^T)"), t.dim_style()),
        ]));
    }
}
