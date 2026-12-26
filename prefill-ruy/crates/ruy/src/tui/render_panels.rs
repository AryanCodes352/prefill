use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Paragraph};

use crate::engine::permissions::RiskLevel;
use crate::tui::app::{AppState, PendingApproval};
use crate::tui::commands::SlashCommand;
use crate::tui::mouse::{HitMap, HitTarget};
use crate::tui::render_feed_helpers::wrap_plain_lines;
use crate::tui::theme::{active_theme, keycap};

const MAX_APPROVAL_PREVIEW_LINES: usize = 10;
const MAX_COMPOSER_VISIBLE_LINES: usize = 6;

/// Computes the approval panel height for a given inner width (header + preview lines + action bar).
pub(super) fn approval_height(approval: &PendingApproval, width: u16) -> u16 {
    let inner_w = width.saturating_sub(4).max(16) as usize;
    let preview_rows = wrap_plain_lines(&approval.preview, inner_w)
        .len()
        .clamp(1, MAX_APPROVAL_PREVIEW_LINES);
    (preview_rows + 2) as u16
}

/// Computes the composer height for soft-wrapped input lines (clamped to 1..=6 + 2 padding rows).
pub(super) fn composer_height(input: &str, width: u16) -> u16 {
    let inner_w = width.saturating_sub(5).max(8) as usize;
    let rows = if input.is_empty() {
        1
    } else {
        wrap_input_rows(input, inner_w).len()
    };
    (rows.clamp(1, MAX_COMPOSER_VISIBLE_LINES) + 2) as u16
}

/// Floating `/` command autocomplete rendered above the composer without shifting layout.
pub(super) fn render_command_popup(
    frame: &mut Frame<'_>,
    area: Rect,
    matches: &[&SlashCommand],
    selected: usize,
    hit_map: &mut HitMap,
) {
    let t = active_theme();
    frame.render_widget(Clear, area);
    hit_map.popup_rect = Some(area);
    let chosen = selected.min(matches.len().saturating_sub(1));
    let mut lines = vec![Line::from(vec![
        Span::styled("│ ", Style::new().fg(t.border_active).bg(t.bg_surface)),
        Span::styled("commands", t.bold_primary().bg(t.bg_surface)),
        Span::styled(
            "  ↑↓ select · Tab complete · Click/Enter run",
            t.dim_style().bg(t.bg_surface),
        ),
    ])];

    for (i, cmd) in matches.iter().take(7).enumerate() {
        let row_rect = Rect::new(area.x, area.y.saturating_add(i as u16 + 1), area.width, 1);
        hit_map.push(row_rect, HitTarget::CommandPopupItem(i));
        let is_sel = i == chosen;
        let bg = if is_sel { t.bg_select } else { t.bg_surface };
        let marker = if is_sel { "▸ " } else { "  " };
        lines.push(Line::from(vec![
            Span::styled("│ ", Style::new().fg(t.border_active).bg(bg)),
            Span::styled(marker, Style::new().fg(t.accent).bg(bg)),
            Span::styled(
                format!("{:<24}", cmd.usage),
                Style::new()
                    .fg(t.text_primary)
                    .bg(bg)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(cmd.description, t.secondary_style().bg(bg)),
        ]));
    }
    frame.render_widget(
        Paragraph::new(lines).style(Style::new().bg(t.bg_surface)),
        area,
    );
}

/// Quiet left-accented queue tray rendered above the composer when follow-ups are queued.
pub(super) fn render_queue_tray(frame: &mut Frame<'_>, area: Rect, app: &AppState) {
    let t = active_theme();
    let mut lines = vec![Line::from(vec![
        Span::styled("│ ", Style::new().fg(t.border_busy).bg(t.bg_card)),
        Span::styled(
            format!("queued ({})", app.queue.len()),
            Style::new()
                .fg(t.accent)
                .bg(t.bg_card)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("  Alt+↑ edit · /queue clear", t.dim_style().bg(t.bg_card)),
    ])];

    for (i, item) in app.queue.iter().take(3).enumerate() {
        let preview = item.lines().next().unwrap_or("");
        lines.push(Line::from(vec![
            Span::styled("│ ", Style::new().fg(t.border_busy).bg(t.bg_card)),
            Span::styled(
                format!(" {} ", i + 1),
                Style::new().fg(t.accent).bg(t.bg_pill),
            ),
            Span::styled(format!(" {preview}"), t.secondary_style().bg(t.bg_card)),
        ]));
    }
    frame.render_widget(
        Paragraph::new(lines).style(Style::new().bg(t.bg_card)),
        area,
    );
}

/// Multi-line left-accented approval panel for Write / Destructive tool calls.
pub(super) fn render_approval(
    frame: &mut Frame<'_>,
    area: Rect,
    approval: &PendingApproval,
    hit_map: &mut HitMap,
) {
    let t = active_theme();
    let (badge, color) = match approval.risk {
        RiskLevel::Destructive => ("DESTRUCTIVE", t.status_err),
        RiskLevel::Write => ("WRITE", t.status_warn),
        RiskLevel::ReadOnly => ("READ", t.border_active),
    };
    let inner_w = area.width.saturating_sub(4).max(16) as usize;
    let wrapped = wrap_plain_lines(&approval.preview, inner_w);
    let truncated = wrapped.len() > MAX_APPROVAL_PREVIEW_LINES;

    let mut lines = vec![Line::from(vec![
        Span::styled("│ ", Style::new().fg(color).bg(t.bg_surface)),
        Span::styled(
            format!(" {badge} "),
            Style::new()
                .fg(t.contrast_fg())
                .bg(color)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!("  {}", approval.name),
            t.bold_primary().bg(t.bg_surface),
        ),
    ])];

    for (idx, row) in wrapped
        .into_iter()
        .take(MAX_APPROVAL_PREVIEW_LINES)
        .enumerate()
    {
        let text = if truncated && idx + 1 == MAX_APPROVAL_PREVIEW_LINES {
            format!("{row} …")
        } else {
            row
        };
        let style = if text.starts_with('+') && !text.starts_with("+++") {
            Style::new().fg(t.status_ok).bg(t.bg_surface)
        } else if text.starts_with('-') && !text.starts_with("---") {
            Style::new().fg(t.status_err).bg(t.bg_surface)
        } else {
            t.secondary_style().bg(t.bg_surface)
        };
        lines.push(Line::from(vec![
            Span::styled("│   ", Style::new().fg(color).bg(t.bg_surface)),
            Span::styled(text, style),
        ]));
    }

    let action_y = area.y.saturating_add(lines.len() as u16);
    let mut action_row = vec![Span::styled(
        "│   ",
        Style::new().fg(color).bg(t.bg_surface),
    )];
    let mut x = area.x.saturating_add(4);
    for (k, label, target) in [
        ("y", "Approve", HitTarget::ApprovalApprove),
        ("a", "Always", HitTarget::ApprovalAlways),
        ("n", "Deny", HitTarget::ApprovalDeny),
        ("Esc", "Cancel", HitTarget::ApprovalCancel),
    ] {
        let spans = keycap(k, label);
        let w: u16 = spans.iter().map(|s| s.width() as u16).sum();
        hit_map.push(Rect::new(x, action_y, w, 1), target);
        x = x.saturating_add(w);
        action_row.extend(spans);
    }
    lines.push(Line::from(action_row));
    frame.render_widget(
        Paragraph::new(lines).style(Style::new().bg(t.bg_surface)),
        area,
    );
}

/// Calm borderless surface composer with soft-wrapping and cursor-following viewport.
pub(super) fn render_composer(frame: &mut Frame<'_>, area: Rect, app: &AppState) {
    let t = active_theme();
    let rail_color = if app.pending_approval.is_some() {
        t.border_dim
    } else if app.is_busy() {
        if app.pending_steers > 0 {
            t.border_steer
        } else {
            t.border_busy
        }
    } else {
        t.border_active
    };
    let rail = Span::styled("│ ", Style::new().fg(rail_color).bg(t.bg_surface));
    let inner_w = area.width.saturating_sub(5).max(8) as usize;
    let visible_rows = area.height.saturating_sub(2).max(1) as usize;

    let mut lines = vec![Line::from(rail.clone())];
    if app.input.is_empty() {
        let placeholder = if app.is_busy() {
            "Queue next prompt (Enter) or steer active run (Alt+S)…"
        } else {
            "Ask anything, or press / for commands…"
        };
        lines.push(Line::from(vec![
            rail.clone(),
            Span::styled("› ", t.prompt_style().bg(t.bg_surface)),
            Span::styled("█", Style::new().fg(t.text_primary).bg(t.bg_surface)),
            Span::styled(format!(" {placeholder}"), t.dim_style().bg(t.bg_surface)),
        ]));
    } else {
        let (visual_lines, cursor_row) =
            build_wrapped_cursor_lines(&app.input, app.cursor, inner_w);
        let start_row = if cursor_row >= visible_rows {
            cursor_row + 1 - visible_rows
        } else {
            0
        };
        for line in visual_lines.into_iter().skip(start_row).take(visible_rows) {
            let mut spans = vec![rail.clone()];
            spans.extend(line.spans);
            lines.push(Line::from(spans));
        }
    }
    lines.push(Line::from(rail));

    frame.render_widget(
        Paragraph::new(lines).style(Style::new().bg(t.bg_surface)),
        area,
    );
}

/// Splits `input` into byte-range slices soft-wrapped to `width` characters.
fn wrap_input_rows(input: &str, width: usize) -> Vec<(usize, usize, bool)> {
    let mut rows = Vec::new();
    let mut offset = 0usize;
    for (line_idx, part) in input.split('\n').enumerate() {
        let is_first_line = line_idx == 0;
        if part.is_empty() {
            rows.push((offset, offset, is_first_line));
            offset += 1;
            continue;
        }
        let mut chunk_start = 0usize;
        let mut chars_in_chunk = 0usize;
        for (byte_idx, _) in part.char_indices() {
            if chars_in_chunk >= width {
                rows.push((
                    offset + chunk_start,
                    offset + byte_idx,
                    is_first_line && chunk_start == 0,
                ));
                chunk_start = byte_idx;
                chars_in_chunk = 0;
            }
            chars_in_chunk += 1;
        }
        rows.push((
            offset + chunk_start,
            offset + part.len(),
            is_first_line && chunk_start == 0,
        ));
        offset += part.len() + 1;
    }
    rows
}

fn build_wrapped_cursor_lines(
    input: &str,
    cursor: usize,
    width: usize,
) -> (Vec<Line<'static>>, usize) {
    let t = active_theme();
    let clamped = cursor.min(input.len());
    let rows = wrap_input_rows(input, width);
    let mut lines = Vec::with_capacity(rows.len());
    let mut cursor_row = rows.len().saturating_sub(1);
    let mut placed_cursor = false;

    for (row_idx, &(start, end, is_first)) in rows.iter().enumerate() {
        let prefix = if is_first { "› " } else { "  " };
        let slice = &input[start..end];
        let mut spans = vec![Span::styled(prefix, t.prompt_style().bg(t.bg_surface))];

        let next_start = rows.get(row_idx + 1).map(|r| r.0);
        let cursor_on_row = !placed_cursor
            && clamped >= start
            && (clamped < end || (clamped == end && next_start != Some(end)));

        if cursor_on_row {
            placed_cursor = true;
            cursor_row = row_idx;
            let rel = clamped - start;
            let before = &slice[..rel];
            let after = &slice[rel..];
            if !before.is_empty() {
                spans.push(Span::styled(
                    before.to_string(),
                    Style::new().fg(t.text_primary).bg(t.bg_surface),
                ));
            }
            let mut chars = after.chars();
            if let Some(ch) = chars.next() {
                spans.push(Span::styled(
                    ch.to_string(),
                    Style::new().fg(t.contrast_fg()).bg(t.text_primary),
                ));
                let rest = chars.as_str();
                if !rest.is_empty() {
                    spans.push(Span::styled(
                        rest.to_string(),
                        Style::new().fg(t.text_primary).bg(t.bg_surface),
                    ));
                }
            } else {
                spans.push(Span::styled(
                    "█",
                    Style::new().fg(t.text_primary).bg(t.bg_surface),
                ));
            }
        } else {
            spans.push(Span::styled(
                slice.to_string(),
                Style::new().fg(t.text_primary).bg(t.bg_surface),
            ));
        }

        lines.push(Line::from(spans));
    }

    (lines, cursor_row)
}
