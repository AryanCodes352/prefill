use ratatui::Frame;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};

use crate::engine::permissions::PermissionMode;
use crate::engine::state::UserCommand;
use crate::skills::SkillMeta;
use crate::tui::app::{AppState, FeedItem, UiAction};
use crate::tui::mouse::HitMap;
use crate::tui::render_modal_extra::{modal_footer, modal_search_header, rail, render_list_box};
use crate::tui::setup::ActiveModal;
use crate::tui::theme::active_theme;
use crate::types::ReasoningEffort;

pub struct ModeOption {
    pub mode: PermissionMode,
    pub name: &'static str,
    pub description: &'static str,
}

pub const MODE_OPTIONS: &[ModeOption] = &[
    ModeOption {
        mode: PermissionMode::Plan,
        name: "plan",
        description: "Read-only exploration & planning (blocks file edits and shell)",
    },
    ModeOption {
        mode: PermissionMode::Interactive,
        name: "ask",
        description: "Ask confirmation before every file edit or shell command",
    },
    ModeOption {
        mode: PermissionMode::AutoEdit,
        name: "build",
        description: "Auto-approve file edits; ask only before shell commands",
    },
    ModeOption {
        mode: PermissionMode::AutoApprove,
        name: "auto",
        description: "Full autonomy — auto-approve file edits and shell commands",
    },
];

pub struct ReasoningOption {
    pub effort: ReasoningEffort,
    pub name: &'static str,
    pub description: &'static str,
}

pub const REASONING_OPTIONS: &[ReasoningOption] = &[
    ReasoningOption {
        effort: ReasoningEffort::Off,
        name: "off",
        description: "No extended thinking — fastest, lowest token usage",
    },
    ReasoningOption {
        effort: ReasoningEffort::Low,
        name: "low",
        description: "Light reasoning (2k budget) — best default for quick tasks",
    },
    ReasoningOption {
        effort: ReasoningEffort::Medium,
        name: "medium",
        description: "Balanced thinking (8k budget) for multi-file debugging",
    },
    ReasoningOption {
        effort: ReasoningEffort::High,
        name: "high",
        description: "Deep thinking (16k budget) for complex architecture & bugs",
    },
];

pub fn filtered_modes(query: &str) -> Vec<&'static ModeOption> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return MODE_OPTIONS.iter().collect();
    }
    MODE_OPTIONS
        .iter()
        .filter(|m| m.name.contains(&q) || m.description.to_ascii_lowercase().contains(&q))
        .collect()
}

pub fn filtered_reasonings(query: &str) -> Vec<&'static ReasoningOption> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return REASONING_OPTIONS.iter().collect();
    }
    REASONING_OPTIONS
        .iter()
        .filter(|r| r.name.contains(&q) || r.description.to_ascii_lowercase().contains(&q))
        .collect()
}

pub fn filtered_skills<'a>(query: &str, skills: &'a [SkillMeta]) -> Vec<&'a SkillMeta> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return skills.iter().collect();
    }
    skills
        .iter()
        .filter(|s| {
            s.name.to_ascii_lowercase().contains(&q)
                || s.description.to_ascii_lowercase().contains(&q)
        })
        .collect()
}

impl AppState {
    pub fn open_mode_modal(&mut self) {
        let selected = MODE_OPTIONS
            .iter()
            .position(|m| m.mode == self.permission_mode)
            .unwrap_or(1);
        self.modal = Some(ActiveModal::ModePicker {
            query: String::new(),
            selected,
        });
    }

    pub fn open_reasoning_modal(&mut self) {
        let selected = REASONING_OPTIONS
            .iter()
            .position(|r| r.effort == self.reasoning)
            .unwrap_or(1);
        self.modal = Some(ActiveModal::ReasoningPicker {
            query: String::new(),
            selected,
        });
    }

    pub fn open_skills_modal(&mut self) {
        let skills = self.skills.list().to_vec();
        if skills.is_empty() {
            self.set_toast("No skills found in .ruy/skills or ~/.config/ruy/skills");
            return;
        }
        self.modal = Some(ActiveModal::SkillPicker {
            query: String::new(),
            selected: 0,
            skills,
        });
    }

    pub fn apply_mode_choice(&mut self, mode: PermissionMode) -> UiAction {
        self.permission_mode = mode;
        self.modal = None;
        self.set_toast(format!("Mode: {}", mode.label()));
        UiAction::Send(UserCommand::SetPermissionMode(mode))
    }

    pub fn apply_reasoning_choice(&mut self, effort: ReasoningEffort) -> UiAction {
        self.reasoning = effort;
        self.modal = None;
        let label = REASONING_OPTIONS
            .iter()
            .find(|r| r.effort == effort)
            .map_or("low", |r| r.name);
        self.set_toast(format!("Reasoning: {label}"));
        UiAction::Send(UserCommand::SetReasoning(effort))
    }

    pub fn apply_skill_choice(&mut self, name: &str) -> UiAction {
        self.modal = None;
        match self.skills.load_body(name) {
            Ok(body) => {
                let prompt = format!("Apply the `{name}` skill instructions below:\n\n{body}");
                self.feed
                    .push(FeedItem::System(format!("Loaded skill `{name}`")));
                self.dispatch_steer(prompt)
            }
            Err(err) => {
                self.set_toast(err);
                UiAction::None
            }
        }
    }
}

pub(super) fn render_mode_modal(
    frame: &mut Frame<'_>,
    query: &str,
    selected: usize,
    active: PermissionMode,
    hit_map: &mut HitMap,
) {
    let list = filtered_modes(query);
    let rows: Vec<(&str, &str, bool)> = list
        .iter()
        .map(|o| (o.name, o.description, o.mode == active))
        .collect();
    render_option_modal(
        frame,
        "MODE",
        query,
        "Pick agent mode (plan / ask / build / auto)…",
        selected,
        &rows,
        hit_map,
    );
}

pub(super) fn render_reasoning_modal(
    frame: &mut Frame<'_>,
    query: &str,
    selected: usize,
    active: ReasoningEffort,
    hit_map: &mut HitMap,
) {
    let list = filtered_reasonings(query);
    let rows: Vec<(&str, &str, bool)> = list
        .iter()
        .map(|o| (o.name, o.description, o.effort == active))
        .collect();
    render_option_modal(
        frame,
        "REASONING / THINKING",
        query,
        "Pick reasoning effort (off / low / medium / high)…",
        selected,
        &rows,
        hit_map,
    );
}

fn render_option_modal(
    frame: &mut Frame<'_>,
    title: &'static str,
    query: &str,
    placeholder: &'static str,
    selected: usize,
    rows: &[(&str, &str, bool)],
    hit_map: &mut HitMap,
) {
    let t = active_theme();
    let w = 72u16.min(frame.area().width.saturating_sub(4));
    let mut lines = modal_search_header(title, query, placeholder, t.border_active, w);
    if rows.is_empty() {
        lines.push(Line::from(vec![
            rail(t.border_active, t.bg_surface),
            Span::styled("  No matching option", t.dim_style().bg(t.bg_surface)),
        ]));
    } else {
        for (i, &(name, desc, is_active)) in rows.iter().enumerate() {
            let bg = if i == selected {
                t.bg_select
            } else {
                t.bg_surface
            };
            let marker = if i == selected { "▸ " } else { "  " };
            let badge = if is_active { " ✓" } else { "" };
            lines.push(Line::from(vec![
                rail(t.border_active, bg),
                Span::styled(marker, Style::new().fg(t.accent).bg(bg)),
                Span::styled(
                    format!("{name:<8}"),
                    Style::new()
                        .fg(t.text_primary)
                        .bg(bg)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(desc.to_string(), t.secondary_style().bg(bg)),
                Span::styled(badge, Style::new().fg(t.status_ok).bg(bg)),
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
        rows.len().max(1) as u16 + 5,
        rows.len(),
        lines,
        hit_map,
    );
}

pub(super) fn render_skills_modal(
    frame: &mut Frame<'_>,
    query: &str,
    selected: usize,
    skills: &[SkillMeta],
    hit_map: &mut HitMap,
) {
    let t = active_theme();
    let list = filtered_skills(query, skills);
    let w = 72u16.min(frame.area().width.saturating_sub(4));
    let mut lines = modal_search_header(
        "SKILLS",
        query,
        "Filter discovered SKILL.md skills…",
        t.border_active,
        w,
    );
    if list.is_empty() {
        lines.push(Line::from(vec![
            rail(t.border_active, t.bg_surface),
            Span::styled("  No matching skills", t.dim_style().bg(t.bg_surface)),
        ]));
    } else {
        for (i, s) in list.iter().take(10).enumerate() {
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
                    format!("{:<20}", s.name),
                    Style::new()
                        .fg(t.text_primary)
                        .bg(bg)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(s.description.clone(), t.secondary_style().bg(bg)),
            ]));
        }
    }
    lines.push(modal_footer(
        t.border_active,
        &[("↑↓", "move"), ("Enter", "load skill"), ("Esc", "close")],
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
