use ratatui::Frame;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};

use crate::config_store::{load_env_map, preset_has_key};
use crate::tui::app::AppState;
use crate::tui::mouse::HitMap;
use crate::tui::pickers::{render_mode_modal, render_reasoning_modal, render_skills_modal};
use crate::tui::render_modal_extra::{
    modal_footer, modal_search_header, rail, render_key_modal, render_list_box,
    render_rename_tab_modal, render_session_modal, render_theme_modal,
};
use crate::tui::setup::{
    ActiveModal, filtered_models, filtered_palette, filtered_presets, filtered_search_presets,
};
use crate::tui::theme::active_theme;

/// Renders the active floating modal with a calm, theme-aware `│`-rail surface.
pub(super) fn render_modal(
    frame: &mut Frame<'_>,
    modal: &ActiveModal,
    app: &AppState,
    hit_map: &mut HitMap,
) {
    match modal {
        ActiveModal::CommandPalette { query, selected } => {
            render_palette_modal(frame, query, *selected, hit_map);
        }
        ActiveModal::ProviderPicker { query, selected } => {
            render_provider_modal(frame, query, *selected, hit_map);
        }
        ActiveModal::WebSearchPicker { query, selected } => {
            render_web_modal(frame, query, *selected, hit_map);
        }
        ActiveModal::ThemePicker {
            query, selected, ..
        } => {
            render_theme_modal(frame, query, *selected, hit_map);
        }
        ActiveModal::SessionPicker {
            query,
            selected,
            sessions,
        } => {
            render_session_modal(frame, query, *selected, sessions, hit_map);
        }
        ActiveModal::ModePicker { query, selected } => {
            render_mode_modal(frame, query, *selected, app.permission_mode, hit_map);
        }
        ActiveModal::ReasoningPicker { query, selected } => {
            render_reasoning_modal(frame, query, *selected, app.reasoning, hit_map);
        }
        ActiveModal::SkillPicker {
            query,
            selected,
            skills,
        } => {
            render_skills_modal(frame, query, *selected, skills, hit_map);
        }
        ActiveModal::ModelPicker {
            query,
            selected,
            suggestions,
        } => render_model_modal(frame, query, *selected, suggestions, hit_map),
        ActiveModal::ApiKeyInput {
            provider_name,
            env_var,
            value,
            save_to_env,
            ..
        } => render_key_modal(frame, provider_name, env_var, value, *save_to_env, hit_map),
        ActiveModal::RenameTab { tab_idx, value } => {
            render_rename_tab_modal(frame, *tab_idx, value, hit_map);
        }
    }
}

fn render_palette_modal(frame: &mut Frame<'_>, query: &str, selected: usize, hit_map: &mut HitMap) {
    let t = active_theme();
    let list = filtered_palette(query);
    let w = 68u16.min(frame.area().width.saturating_sub(4));
    let mut lines = modal_search_header("COMMANDS", query, "Filter commands…", t.border_active, w);
    if list.is_empty() {
        lines.push(Line::from(vec![
            rail(t.border_active, t.bg_surface),
            Span::styled("  No matching commands", t.dim_style().bg(t.bg_surface)),
        ]));
    } else {
        for (i, cmd) in list.iter().take(10).enumerate() {
            let bg = if i == selected {
                t.bg_select
            } else {
                t.bg_surface
            };
            let marker = if i == selected { "▸ " } else { "  " };
            lines.push(Line::from(vec![
                rail(t.border_active, bg),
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
    }
    lines.push(modal_footer(
        t.border_active,
        &[("↑↓", "move"), ("Enter", "run"), ("Esc", "close")],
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

fn render_provider_modal(
    frame: &mut Frame<'_>,
    query: &str,
    selected: usize,
    hit_map: &mut HitMap,
) {
    let t = active_theme();
    let env = load_env_map();
    let list = filtered_presets(query);
    let w = 66u16.min(frame.area().width.saturating_sub(4));
    let mut lines = modal_search_header(
        "PROVIDERS",
        query,
        "Type to filter providers…",
        t.border_active,
        w,
    );
    if list.is_empty() {
        lines.push(Line::from(vec![
            rail(t.border_active, t.bg_surface),
            Span::styled("  No matching providers", t.dim_style().bg(t.bg_surface)),
        ]));
    } else {
        for (i, p) in list.iter().take(11).enumerate() {
            let bg = if i == selected {
                t.bg_select
            } else {
                t.bg_surface
            };
            let marker = if i == selected { "▸ " } else { "  " };
            let (badge, color) = if !p.key_required {
                ("local", t.text_primary)
            } else if preset_has_key(&env, p) {
                ("✓ ready", t.status_ok)
            } else {
                ("key", t.status_warn)
            };
            lines.push(Line::from(vec![
                rail(t.border_active, bg),
                Span::styled(marker, Style::new().fg(t.accent).bg(bg)),
                Span::styled(
                    format!("{:<14}", p.name),
                    Style::new()
                        .fg(t.text_primary)
                        .bg(bg)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("{:<28}", p.default_model),
                    t.secondary_style().bg(bg),
                ),
                Span::styled(format!(" {badge} "), Style::new().fg(color).bg(bg)),
            ]));
        }
    }
    lines.push(modal_footer(
        t.border_active,
        &[("↑↓", "move"), ("Enter", "select"), ("Esc", "close")],
    ));
    render_list_box(
        frame,
        w,
        list.len().clamp(1, 11) as u16 + 5,
        list.len().min(11),
        lines,
        hit_map,
    );
}

fn render_web_modal(frame: &mut Frame<'_>, query: &str, selected: usize, hit_map: &mut HitMap) {
    let t = active_theme();
    let env = load_env_map();
    let list = filtered_search_presets(query);
    let w = 68u16.min(frame.area().width.saturating_sub(4));
    let mut lines = modal_search_header(
        "INTERNET SEARCH",
        query,
        "Pick search API (/web off to disable)…",
        t.border_active,
        w,
    );
    for (i, p) in list.iter().enumerate() {
        let bg = if i == selected {
            t.bg_select
        } else {
            t.bg_surface
        };
        let marker = if i == selected { "▸ " } else { "  " };
        let has_key = env.get(p.env_var).is_some_and(|v| !v.trim().is_empty());
        let (badge, color) = if has_key {
            ("✓ ready", t.status_ok)
        } else {
            ("key", t.status_warn)
        };
        lines.push(Line::from(vec![
            rail(t.border_active, bg),
            Span::styled(marker, Style::new().fg(t.accent).bg(bg)),
            Span::styled(
                format!("{:<10}", p.name),
                Style::new()
                    .fg(t.text_primary)
                    .bg(bg)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(format!("{:<40}", p.description), t.secondary_style().bg(bg)),
            Span::styled(format!(" {badge} "), Style::new().fg(color).bg(bg)),
        ]));
    }
    lines.push(modal_footer(
        t.border_active,
        &[("↑↓", "move"), ("Enter", "select"), ("Esc", "close")],
    ));
    render_list_box(
        frame,
        w,
        list.len().clamp(1, 6) as u16 + 5,
        list.len(),
        lines,
        hit_map,
    );
}

fn render_model_modal(
    frame: &mut Frame<'_>,
    query: &str,
    selected: usize,
    suggestions: &[&str],
    hit_map: &mut HitMap,
) {
    let t = active_theme();
    let list = filtered_models(query, suggestions);
    let w = 62u16.min(frame.area().width.saturating_sub(4));
    let mut lines = modal_search_header(
        "MODELS",
        query,
        "Filter or type any model ID…",
        t.border_active,
        w,
    );
    if list.is_empty() {
        lines.push(Line::from(vec![
            rail(t.border_active, t.bg_select),
            Span::styled("▸ ", Style::new().fg(t.accent).bg(t.bg_select)),
            Span::styled(
                format!("Use custom model: {query}"),
                Style::new().fg(t.text_primary).bg(t.bg_select),
            ),
        ]));
    } else {
        for (i, model) in list.iter().enumerate() {
            let bg = if i == selected {
                t.bg_select
            } else {
                t.bg_surface
            };
            let marker = if i == selected { "▸ " } else { "  " };
            lines.push(Line::from(vec![
                rail(t.border_active, bg),
                Span::styled(marker, Style::new().fg(t.accent).bg(bg)),
                Span::styled((*model).to_string(), Style::new().fg(t.text_primary).bg(bg)),
            ]));
        }
    }
    lines.push(modal_footer(
        t.border_active,
        &[("↑↓", "move"), ("Enter", "apply"), ("Esc", "close")],
    ));
    render_list_box(
        frame,
        w,
        list.len().max(1) as u16 + 5,
        list.len().max(1),
        lines,
        hit_map,
    );
}
