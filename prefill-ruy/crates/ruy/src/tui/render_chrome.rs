use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::engine::state::AgentState;
use crate::pricing::{estimate_cost_usd, format_cost};
use crate::tui::app::AppState;
use crate::tui::mouse::{HitMap, HitTarget};
use crate::tui::theme::{active_theme, format_duration, format_tokens, pixel_spinner};
use crate::types::ReasoningEffort;

/// Renders a unified browser/OpenCode-style top tab strip + matching active-tab underline row.
/// Uses strictly width-1 glyphs so terminals never auto-scroll or misalign mouse coordinates.
pub(super) fn render_top_chrome(
    frame: &mut Frame<'_>,
    tab_area: Rect,
    underline_area: Rect,
    app: &AppState,
    hit_map: &mut HitMap,
) {
    let t = active_theme();
    let rail_bg = t.bg_surface;
    let total_w = tab_area.width as usize;

    // Build right-side cluster: " 0% · 0 tok · $0.00  [ Sessions ]"
    let ratio = if app.context_limit == 0 {
        0.0
    } else {
        app.total_usage.total() as f64 / app.context_limit as f64
    };
    let pct_style = if ratio >= 0.85 {
        Style::new().fg(t.status_err).bg(rail_bg)
    } else if ratio >= 0.70 {
        Style::new().fg(t.status_warn).bg(rail_bg)
    } else {
        Style::new().fg(t.text_dim).bg(rail_bg)
    };
    let tok = format_tokens(app.total_usage.total());
    let cost = format_cost(estimate_cost_usd(&app.model, app.total_usage));
    let pct_txt = format!("{:>2.0}%", (ratio * 100.0).min(100.0));
    let meta_txt = format!(" · {tok} tok · {cost} ");
    let sessions_txt = " Sessions ";
    let right_w = pct_txt.chars().count() + meta_txt.chars().count() + sessions_txt.len() + 1;
    let tabs_budget = total_w.saturating_sub(right_w + 1);

    let mut spans: Vec<Span<'static>> = Vec::new();
    let mut used = 0usize;
    let mut active_span_range: Option<(usize, usize)> = None;

    if app.tab_badges.is_empty() {
        let brand = format!(" ruy · {} ", app.workspace_name);
        used = brand.chars().count().min(tabs_budget);
        let clipped: String = brand.chars().take(used).collect();
        spans.push(Span::styled(
            clipped,
            Style::new()
                .fg(t.text_primary)
                .bg(t.bg_canvas)
                .add_modifier(Modifier::BOLD),
        ));
        active_span_range = Some((0, used));
    } else {
        let multi = app.tab_badges.len() > 1;
        for (idx, badge) in app.tab_badges.iter().enumerate() {
            let (bg, fg, modf) = if badge.active {
                (t.bg_canvas, t.text_primary, Modifier::BOLD)
            } else {
                (rail_bg, t.text_secondary, Modifier::empty())
            };
            let (dot, dot_fg) = if badge.needs_approval {
                ("!", t.status_err)
            } else if badge.busy {
                ("*", t.status_warn)
            } else if badge.active {
                ("*", t.accent)
            } else {
                (" ", t.text_dim)
            };
            let title: String = badge.title.chars().take(16).collect();
            let body_txt = format!(" {dot} {}: {title} ", badge.index);
            let close_txt = if multi { "x " } else { "" };
            let sep_w = usize::from(!badge.active);
            let tab_w = body_txt.chars().count() + close_txt.len();
            if used + tab_w + sep_w + 4 > tabs_budget {
                break;
            }

            let start_col = used;
            let body_w = body_txt.chars().count();
            let close_w = close_txt.len();

            hit_map.push(
                Rect::new(
                    tab_area.x.saturating_add(start_col as u16),
                    tab_area.y,
                    body_w as u16,
                    1,
                ),
                HitTarget::Tab(idx),
            );
            if close_w > 0 {
                hit_map.push(
                    Rect::new(
                        tab_area.x.saturating_add((start_col + body_w) as u16),
                        tab_area.y,
                        close_w as u16,
                        1,
                    ),
                    HitTarget::CloseTab(idx),
                );
            }

            spans.push(Span::styled(" ", Style::new().bg(bg)));
            spans.push(Span::styled(dot, Style::new().fg(dot_fg).bg(bg)));
            spans.push(Span::styled(
                format!(" {}: {title} ", badge.index),
                Style::new().fg(fg).bg(bg).add_modifier(modf),
            ));
            if close_w > 0 {
                spans.push(Span::styled(close_txt, Style::new().fg(t.text_dim).bg(bg)));
            }
            if badge.active {
                active_span_range = Some((start_col, start_col + tab_w));
            } else {
                spans.push(Span::styled("│", Style::new().fg(t.border_dim).bg(rail_bg)));
            }
            used += tab_w + sep_w;
        }

        let plus_txt = " + ";
        if used + plus_txt.len() <= tabs_budget {
            hit_map.push(
                Rect::new(
                    tab_area.x.saturating_add(used as u16),
                    tab_area.y,
                    plus_txt.len() as u16,
                    1,
                ),
                HitTarget::NewTab,
            );
            spans.push(Span::styled(
                plus_txt,
                Style::new()
                    .fg(t.accent)
                    .bg(rail_bg)
                    .add_modifier(Modifier::BOLD),
            ));
            used += plus_txt.len();
        }
    }

    let pad = total_w.saturating_sub(used + right_w);
    if pad > 0 {
        spans.push(Span::styled(" ".repeat(pad), Style::new().bg(rail_bg)));
    }
    if total_w >= right_w {
        let sessions_x = tab_area
            .x
            .saturating_add((total_w.saturating_sub(sessions_txt.len() + 1)) as u16);
        hit_map.push(
            Rect::new(sessions_x, tab_area.y, sessions_txt.len() as u16, 1),
            HitTarget::OpenSessions,
        );
        spans.push(Span::styled(pct_txt, pct_style));
        spans.push(Span::styled(
            meta_txt,
            Style::new().fg(t.text_dim).bg(rail_bg),
        ));
        spans.push(Span::styled(
            sessions_txt,
            Style::new().fg(t.text_primary).bg(t.bg_pill),
        ));
        spans.push(Span::styled(" ", Style::new().bg(rail_bg)));
    }

    frame.render_widget(
        Paragraph::new(Line::from(spans)).style(Style::new().bg(rail_bg)),
        tab_area,
    );

    // Draw the crisp underline row: accent line directly under the active tab, subtle hairline elsewhere.
    let mut u_spans = Vec::new();
    let uw = underline_area.width as usize;
    if let Some((a_start, a_end)) = active_span_range {
        let s = a_start.min(uw);
        let e = a_end.min(uw);
        if s > 0 {
            u_spans.push(Span::styled("─".repeat(s), Style::new().fg(t.border_dim)));
        }
        if e > s {
            u_spans.push(Span::styled("━".repeat(e - s), Style::new().fg(t.accent)));
        }
        if e < uw {
            u_spans.push(Span::styled(
                "─".repeat(uw - e),
                Style::new().fg(t.border_dim),
            ));
        }
    } else {
        u_spans.push(Span::styled("─".repeat(uw), Style::new().fg(t.border_dim)));
    }
    frame.render_widget(
        Paragraph::new(Line::from(u_spans)).style(Style::new().bg(t.bg_canvas)),
        underline_area,
    );
}

/// Interactive status footer with strictly clamped width and clickable model/reasoning/mode/palette controls.
pub(super) fn render_footer(
    frame: &mut Frame<'_>,
    area: Rect,
    app: &AppState,
    hit_map: &mut HitMap,
) {
    let t = active_theme();
    let spin = pixel_spinner(app.tick);
    let elapsed = app
        .run_started_at
        .map(|s| format!(" {}", format_duration(s.elapsed().as_millis() as u64)))
        .unwrap_or_default();

    let (glyph, label, glyph_color) = match app.agent_state {
        AgentState::Idle => ("•", "ready".to_string(), t.status_ok),
        AgentState::Streaming => (spin, format!("streaming{elapsed}"), t.status_warn),
        AgentState::AwaitingApproval => (spin, format!("approval{elapsed}"), t.status_err),
        AgentState::RunningTools => (spin, format!("tools{elapsed}"), t.accent),
        AgentState::Compacting => (spin, format!("compacting{elapsed}"), t.border_dim),
        AgentState::Failed => ("x", "error".to_string(), t.status_err),
    };

    let reasoning = match app.reasoning {
        ReasoningEffort::Off => "off",
        ReasoningEffort::Low => "low",
        ReasoningEffort::Medium => "med",
        ReasoningEffort::High => "high",
    };
    let mode = app.permission_mode.label();

    let (right_txt, right_style, right_target) = if let Some((toast, _)) = &app.toast {
        (toast.clone(), Style::new().fg(t.accent), None)
    } else if !app.auto_scroll {
        (
            "scrolled · ^G bottom".to_string(),
            Style::new().fg(t.accent),
            Some(HitTarget::ScrollBottom),
        )
    } else if app.is_busy() {
        (
            "Enter queue · Alt+S steer · Esc stop".to_string(),
            t.dim_style(),
            None,
        )
    } else {
        (
            "^P palette".to_string(),
            t.dim_style(),
            Some(HitTarget::FooterPalette),
        )
    };

    // Leave 1 cell margin on the bottom-right so terminals never auto-scroll on last row.
    let usable_w = (area.width as usize).saturating_sub(1);
    let right_w = right_txt.chars().count();
    let left_budget = usable_w.saturating_sub(right_w + 2);

    let mut spans: Vec<Span<'static>> = Vec::new();
    let mut used = 0usize;

    let mut push_part = |txt: String, style: Style, target: Option<HitTarget>| {
        let w = txt.chars().count();
        if used + w > left_budget {
            return;
        }
        if let Some(tg) = target {
            hit_map.push(
                Rect::new(area.x.saturating_add(used as u16), area.y, w as u16, 1),
                tg,
            );
        }
        spans.push(Span::styled(txt, style));
        used += w;
    };

    push_part(glyph.to_string(), Style::new().fg(glyph_color), None);
    push_part(format!(" {label}"), t.secondary_style(), None);
    push_part(" · ".to_string(), t.dim_style(), None);
    push_part(
        format!("{} ({})", app.model, app.provider),
        t.secondary_style(),
        Some(HitTarget::FooterModel),
    );
    push_part(" · ".to_string(), t.dim_style(), None);
    push_part(
        format!("reason:{reasoning}"),
        t.dim_style(),
        Some(HitTarget::FooterReasoning),
    );
    push_part(" · ".to_string(), t.dim_style(), None);
    push_part(
        format!("mode:{mode}"),
        Style::new().fg(t.accent),
        Some(HitTarget::FooterMode),
    );
    if let Some(web) = &app.web_provider {
        push_part(format!(" · {web}"), t.dim_style(), None);
    }

    let pad = usable_w.saturating_sub(used + right_w);
    if pad > 0 {
        spans.push(Span::raw(" ".repeat(pad)));
    }
    if usable_w >= right_w {
        if let Some(tg) = right_target {
            let rx = area
                .x
                .saturating_add(usable_w.saturating_sub(right_w) as u16);
            hit_map.push(Rect::new(rx, area.y, right_w as u16, 1), tg);
        }
        spans.push(Span::styled(right_txt, right_style));
    }

    frame.render_widget(
        Paragraph::new(Line::from(spans)).style(Style::new().bg(t.bg_canvas)),
        area,
    );
}
