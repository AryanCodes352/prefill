use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Paragraph};

use crate::session::SessionSummary;
use crate::tui::mouse::{HitMap, HitTarget};
use crate::tui::setup::filtered_sessions;
use crate::tui::theme::{active_theme, filtered_themes, keycap};

pub(super) fn render_theme_modal(
    frame: &mut Frame<'_>,
    query: &str,
    selected: usize,
    hit_map: &mut HitMap,
) {
    let t = active_theme();
    let list = filtered_themes(query);
    let w = 64u16.min(frame.area().width.saturating_sub(4));
    let mut lines = modal_search_header(
        "THEMES",
        query,
        "Filter by name or 'light' / 'dark'…",
        t.border_active,
        w,
    );
    if list.is_empty() {
        lines.push(Line::from(vec![
            rail(t.border_active, t.bg_surface),
            Span::styled("  No matching themes", t.dim_style().bg(t.bg_surface)),
        ]));
    } else {
        for (i, theme) in list.iter().take(10).enumerate() {
            let bg = if i == selected {
                t.bg_select
            } else {
                t.bg_surface
            };
            let marker = if i == selected { "▸ " } else { "  " };
            let mode = if theme.is_light { "light" } else { "dark " };
            lines.push(Line::from(vec![
                rail(t.border_active, bg),
                Span::styled(marker, Style::new().fg(t.accent).bg(bg)),
                Span::styled(
                    format!("{:<20}", theme.label),
                    Style::new()
                        .fg(t.text_primary)
                        .bg(bg)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(format!(" {mode}  "), t.dim_style().bg(bg)),
                Span::styled("■", Style::new().fg(theme.accent).bg(bg)),
                Span::styled("■", Style::new().fg(theme.status_ok).bg(bg)),
                Span::styled("■", Style::new().fg(theme.syn_keyword).bg(bg)),
                Span::styled("■", Style::new().fg(theme.syn_type).bg(bg)),
                Span::styled(format!("  {}", theme.name), t.dim_style().bg(bg)),
            ]));
        }
    }
    lines.push(modal_footer(
        t.border_active,
        &[("↑↓", "preview"), ("Enter", "save"), ("Esc", "revert")],
    ));
    render_list_box(
        frame,
        w,
        list.len().clamp(1, 10) as u16 + 5,
        list.len().min(10),
        lines,
        hit_map,
    );
}

pub(super) fn render_session_modal(
    frame: &mut Frame<'_>,
    query: &str,
    selected: usize,
    sessions: &[SessionSummary],
    hit_map: &mut HitMap,
) {
    let t = active_theme();
    let list = filtered_sessions(query, sessions);
    let w = 72u16.min(frame.area().width.saturating_sub(4));
    let mut lines = modal_search_header(
        "SESSIONS",
        query,
        "Filter by session ID, model, or workspace…",
        t.border_active,
        w,
    );
    if list.is_empty() {
        lines.push(Line::from(vec![
            rail(t.border_active, t.bg_surface),
            Span::styled("  No matching sessions", t.dim_style().bg(t.bg_surface)),
        ]));
    } else {
        for (i, s) in list.iter().take(10).enumerate() {
            let bg = if i == selected {
                t.bg_select
            } else {
                t.bg_surface
            };
            let marker = if i == selected { "▸ " } else { "  " };
            let ws = std::path::Path::new(&s.workspace)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(&s.workspace);
            lines.push(Line::from(vec![
                rail(t.border_active, bg),
                Span::styled(marker, Style::new().fg(t.accent).bg(bg)),
                Span::styled(
                    format!("{:<20}", s.id),
                    Style::new()
                        .fg(t.text_primary)
                        .bg(bg)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("{:>3} msgs  ", s.message_count),
                    t.dim_style().bg(bg),
                ),
                Span::styled(format!("{:<20}", s.model), t.secondary_style().bg(bg)),
                Span::styled(format!(" {ws}"), t.dim_style().bg(bg)),
            ]));
        }
    }
    lines.push(modal_footer(
        t.border_active,
        &[("↑↓", "move"), ("Enter", "resume"), ("Esc", "close")],
    ));
    render_list_box(
        frame,
        w,
        list.len().clamp(1, 10) as u16 + 5,
        list.len().min(10),
        lines,
        hit_map,
    );
}

pub(super) fn render_key_modal(
    frame: &mut Frame<'_>,
    provider_name: &str,
    env_var: &str,
    value: &str,
    save_to_env: bool,
    hit_map: &mut HitMap,
) {
    let t = active_theme();
    let w = 64u16.min(frame.area().width.saturating_sub(4));
    let masked = if value.is_empty() {
        "Paste or type API key…".to_string()
    } else {
        "•".repeat(value.chars().count().min(36))
    };
    let mask_style = if value.is_empty() {
        t.dim_style().bg(t.bg_surface)
    } else {
        Style::new().fg(t.text_primary).bg(t.bg_surface)
    };
    let save_box = if save_to_env {
        "[✓] Save to ~/.config/ruy/.env (chmod 0600)"
    } else {
        "[ ] Session only (not written to disk)"
    };
    let lines = vec![
        Line::from(vec![
            rail(t.border_busy, t.bg_surface),
            Span::styled("API KEY", t.bold_primary().bg(t.bg_surface)),
            Span::raw("  "),
            Span::styled(
                format!(" {provider_name} "),
                Style::new().fg(t.text_primary).bg(t.bg_pill),
            ),
            Span::styled(format!("  {env_var}"), t.dim_style().bg(t.bg_surface)),
        ]),
        Line::from(rail(t.border_busy, t.bg_surface)),
        Line::from(vec![
            rail(t.border_busy, t.bg_surface),
            Span::styled("› ", t.prompt_style().bg(t.bg_surface)),
            Span::styled(masked, mask_style),
            Span::styled("█", Style::new().fg(t.text_primary).bg(t.bg_surface)),
        ]),
        Line::from(vec![
            rail(t.border_busy, t.bg_surface),
            Span::styled(save_box, t.secondary_style().bg(t.bg_surface)),
        ]),
        Line::from(rail(t.border_busy, t.bg_surface)),
        modal_footer(
            t.border_busy,
            &[
                ("Enter", "activate"),
                ("Tab", "toggle save"),
                ("Esc", "cancel"),
            ],
        ),
    ];
    let area = render_box(frame, w, 7, lines);
    hit_map.modal_rect = Some(area);
}

pub(super) fn render_rename_tab_modal(
    frame: &mut Frame<'_>,
    tab_idx: usize,
    value: &str,
    hit_map: &mut HitMap,
) {
    let t = active_theme();
    let w = 52u16.min(frame.area().width.saturating_sub(4));
    let display = if value.is_empty() {
        Span::styled("Type new tab name…", t.dim_style().bg(t.bg_surface))
    } else {
        Span::styled(value.to_string(), t.bold_primary().bg(t.bg_surface))
    };
    let lines = vec![
        Line::from(vec![
            rail(t.border_active, t.bg_surface),
            Span::styled(
                format!("RENAME TAB {}", tab_idx + 1),
                t.bold_primary().bg(t.bg_surface),
            ),
        ]),
        Line::from(rail(t.border_active, t.bg_surface)),
        Line::from(vec![
            rail(t.border_active, t.bg_surface),
            Span::styled("› ", t.prompt_style().bg(t.bg_surface)),
            display,
            Span::styled("█", Style::new().fg(t.text_primary).bg(t.bg_surface)),
        ]),
        Line::from(rail(t.border_active, t.bg_surface)),
        modal_footer(t.border_active, &[("Enter", "save"), ("Esc", "cancel")]),
    ];
    let area = render_box(frame, w, 6, lines);
    hit_map.modal_rect = Some(area);
}

pub(super) fn rail(color: Color, bg: Color) -> Span<'static> {
    Span::styled("│ ", Style::new().fg(color).bg(bg))
}

pub(super) fn modal_search_header(
    title: &'static str,
    query: &str,
    placeholder: &'static str,
    color: Color,
    width: u16,
) -> Vec<Line<'static>> {
    let t = active_theme();
    let input_span = if query.is_empty() {
        Span::styled(placeholder, t.dim_style().bg(t.bg_surface))
    } else {
        Span::styled(query.to_string(), t.bold_primary().bg(t.bg_surface))
    };
    let rule_w = width.saturating_sub(4) as usize;
    vec![
        Line::from(vec![
            rail(color, t.bg_surface),
            Span::styled(title, t.bold_primary().bg(t.bg_surface)),
        ]),
        Line::from(vec![
            rail(color, t.bg_surface),
            Span::styled("› ", t.prompt_style().bg(t.bg_surface)),
            input_span,
            Span::styled("█", Style::new().fg(t.text_primary).bg(t.bg_surface)),
        ]),
        Line::from(vec![
            rail(color, t.bg_surface),
            Span::styled(
                "─".repeat(rule_w),
                Style::new().fg(t.border_dim).bg(t.bg_surface),
            ),
        ]),
    ]
}

pub(super) fn modal_footer(color: Color, hints: &[(&'static str, &'static str)]) -> Line<'static> {
    let t = active_theme();
    let mut spans = vec![rail(color, t.bg_surface)];
    for &(k, label) in hints {
        spans.extend(keycap(k, label));
    }
    Line::from(spans)
}

pub(super) fn render_list_box(
    frame: &mut Frame<'_>,
    width: u16,
    desired_h: u16,
    item_count: usize,
    lines: Vec<Line<'static>>,
    hit_map: &mut HitMap,
) {
    let area = render_box(frame, width, desired_h, lines);
    hit_map.modal_rect = Some(area);
    // Search header occupies 3 rows (title, query, divider); items start at y + 3.
    for i in 0..item_count {
        let y = area.y.saturating_add(3 + i as u16);
        if y < area.y.saturating_add(area.height) {
            hit_map.push(Rect::new(area.x, y, area.width, 1), HitTarget::ModalItem(i));
        }
    }
}

pub(super) fn render_box(
    frame: &mut Frame<'_>,
    width: u16,
    desired_h: u16,
    lines: Vec<Line<'static>>,
) -> Rect {
    let t = active_theme();
    let h = desired_h.min(frame.area().height.saturating_sub(2));
    let area = centered_rect(frame.area(), width, h);
    frame.render_widget(Clear, area);
    frame.render_widget(
        Paragraph::new(lines).style(Style::new().bg(t.bg_surface)),
        area,
    );
    area
}

fn centered_rect(area: Rect, width: u16, height: u16) -> Rect {
    let x = area.x + area.width.saturating_sub(width) / 2;
    let y = area.y + area.height.saturating_sub(height) / 2;
    Rect::new(x, y, width.min(area.width), height.min(area.height))
}
