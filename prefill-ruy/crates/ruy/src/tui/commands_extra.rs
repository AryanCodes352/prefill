use crossterm::event::KeyCode;

use crate::engine::permissions::PermissionMode;
use crate::engine::state::UserCommand;
use crate::tui::app::{AppState, UiAction};
use crate::tui::pickers::{filtered_modes, filtered_reasonings, filtered_skills};
use crate::tui::setup::ActiveModal;
use crate::tui::setup_filters::step_search_list;

pub(super) fn handle_mode_cmd(app: &mut AppState, arg: &str) -> UiAction {
    if arg.is_empty() {
        app.open_mode_modal();
        return UiAction::None;
    }
    match PermissionMode::parse(arg) {
        Ok(mode) => app.apply_mode_choice(mode),
        Err(_) => {
            app.set_toast("Expected: /mode plan|ask|build|auto");
            UiAction::None
        }
    }
}

pub(super) fn handle_rewind_cmd(app: &mut AppState, arg: &str) -> UiAction {
    if app.is_busy() {
        app.set_toast("Cancel the active run before /rewind");
        return UiAction::None;
    }
    let steps = if arg.is_empty() {
        1
    } else {
        match arg.parse::<usize>() {
            Ok(n) if n > 0 => n,
            _ => {
                app.set_toast("Usage: /rewind [n] (positive integer)");
                return UiAction::None;
            }
        }
    };
    app.set_toast(format!("Rewinding {steps} turn(s)…"));
    UiAction::Send(UserCommand::Rewind(steps))
}

pub(super) fn handle_skills_cmd(app: &mut AppState) -> UiAction {
    app.open_skills_modal();
    UiAction::None
}

pub(super) fn handle_skill_load_cmd(app: &mut AppState, arg: &str) -> UiAction {
    if arg.is_empty() {
        app.open_skills_modal();
        return UiAction::None;
    }
    app.apply_skill_choice(arg)
}

pub(super) fn handle_sessions_cmd(app: &mut AppState) -> UiAction {
    if app.is_busy() {
        app.set_toast("Wait for current run or open a new tab (/new) to resume");
        return UiAction::None;
    }
    app.open_session_modal();
    UiAction::None
}

pub(super) fn handle_tab_cmd(app: &mut AppState, arg: &str) -> UiAction {
    if arg.is_empty() {
        return UiAction::NextTab;
    }
    match arg.parse::<usize>() {
        Ok(n) if n > 0 => UiAction::SwitchTab(n - 1),
        _ => {
            app.set_toast("Usage: /tab <number> (or Alt+1..9, Alt+[ / Alt+])");
            UiAction::None
        }
    }
}

pub(super) fn handle_rename_cmd(app: &mut AppState, arg: &str) -> UiAction {
    let active_idx = app.tab_badges.iter().position(|b| b.active).unwrap_or(0);
    let trimmed = arg.trim();
    if trimmed.is_empty() {
        app.open_rename_tab_modal(active_idx);
        return UiAction::None;
    }
    UiAction::RenameTab(active_idx, trimmed.chars().take(24).collect())
}

pub(super) fn handle_picker_modal_key(
    app: &mut AppState,
    modal: ActiveModal,
    code: KeyCode,
    ctrl: bool,
    alt: bool,
) -> UiAction {
    match modal {
        ActiveModal::ModePicker {
            mut query,
            mut selected,
        } => {
            let list = filtered_modes(&query);
            if step_search_list(code, ctrl, alt, &mut query, &mut selected, list.len()) {
                return list
                    .get(selected)
                    .map_or(UiAction::None, |m| app.apply_mode_choice(m.mode));
            }
            app.modal = Some(ActiveModal::ModePicker { query, selected });
            UiAction::None
        }
        ActiveModal::ReasoningPicker {
            mut query,
            mut selected,
        } => {
            let list = filtered_reasonings(&query);
            if step_search_list(code, ctrl, alt, &mut query, &mut selected, list.len()) {
                return list
                    .get(selected)
                    .map_or(UiAction::None, |r| app.apply_reasoning_choice(r.effort));
            }
            app.modal = Some(ActiveModal::ReasoningPicker { query, selected });
            UiAction::None
        }
        ActiveModal::SkillPicker {
            mut query,
            mut selected,
            skills,
        } => {
            let list = filtered_skills(&query, &skills);
            if step_search_list(code, ctrl, alt, &mut query, &mut selected, list.len()) {
                return list
                    .get(selected)
                    .map(|s| s.name.clone())
                    .map_or(UiAction::None, |name| app.apply_skill_choice(&name));
            }
            app.modal = Some(ActiveModal::SkillPicker {
                query,
                selected,
                skills,
            });
            UiAction::None
        }
        other => {
            app.modal = Some(other);
            UiAction::None
        }
    }
}

pub(super) fn extract_last_code_block(markdown: &str) -> Option<&str> {
    let mut last: Option<&str> = None;
    let mut rest = markdown;
    while let Some(start) = rest.find("```") {
        let after_open = &rest[start + 3..];
        let body_start = after_open.find('\n').map_or(after_open.len(), |i| i + 1);
        let body = &after_open[body_start..];
        if let Some(end) = body.find("```") {
            last = Some(body[..end].trim_end_matches('\n'));
            rest = &body[end + 3..];
        } else {
            break;
        }
    }
    last
}
