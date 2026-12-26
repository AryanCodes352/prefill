use std::time::{Duration, Instant};

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::Rect;

const DOUBLE_CLICK_WINDOW: Duration = Duration::from_millis(450);

use crate::engine::state::UserCommand;
use crate::tui::app::{AppState, UiAction};
use crate::tui::commands::{execute_slash_command, matching_commands};
use crate::tui::files_picker::{active_at_mention, matching_files};
use crate::tui::setup::ActiveModal;

/// Clickable regions recorded during each frame draw for full-TUI mouse support.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitTarget {
    Tab(usize),
    CloseTab(usize),
    NewTab,
    OpenSessions,
    ApprovalApprove,
    ApprovalAlways,
    ApprovalDeny,
    ApprovalCancel,
    ModalItem(usize),
    CommandPopupItem(usize),
    FilePopupItem(usize),
    FooterModel,
    FooterReasoning,
    FooterMode,
    FooterPalette,
    ScrollBottom,
}

#[derive(Debug, Clone, Default)]
pub struct HitMap {
    pub regions: Vec<(Rect, HitTarget)>,
    pub modal_rect: Option<Rect>,
    pub popup_rect: Option<Rect>,
}

impl HitMap {
    pub fn clear(&mut self) {
        self.regions.clear();
        self.modal_rect = None;
        self.popup_rect = None;
    }

    pub fn push(&mut self, rect: Rect, target: HitTarget) {
        if rect.width > 0 && rect.height > 0 {
            self.regions.push((rect, target));
        }
    }

    pub fn hit_test(&self, col: u16, row: u16) -> Option<HitTarget> {
        // Search in reverse so topmost overlays (modals, popups) win over underlying regions.
        for &(rect, target) in self.regions.iter().rev() {
            if rect_contains(rect, col, row) {
                return Some(target);
            }
        }
        None
    }
}

fn rect_contains(r: Rect, col: u16, row: u16) -> bool {
    col >= r.x
        && col < r.x.saturating_add(r.width)
        && row >= r.y
        && row < r.y.saturating_add(r.height)
}

impl AppState {
    /// Handles all mouse events (left/middle/right clicks + scroll wheel) across the entire TUI.
    pub fn handle_mouse(&mut self, mouse: MouseEvent) -> UiAction {
        let button = match mouse.kind {
            MouseEventKind::ScrollUp => return self.handle_wheel(true),
            MouseEventKind::ScrollDown => return self.handle_wheel(false),
            MouseEventKind::Down(btn) => btn,
            _ => return UiAction::None,
        };

        let (col, row) = (mouse.column, mouse.row);
        let (hit, modal_rect) = {
            let map = self.hit_map.borrow();
            (map.hit_test(col, row), map.modal_rect)
        };

        // Clicking outside an open modal dismisses it cleanly (same as Esc).
        if self.modal.is_some()
            && let Some(mr) = modal_rect
            && !rect_contains(mr, col, row)
        {
            return self.handle_modal_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        }

        // Middle-click on any tab closes it (browser standard).
        if button == MouseButton::Middle {
            return match hit {
                Some(HitTarget::Tab(idx) | HitTarget::CloseTab(idx)) => UiAction::CloseTabAt(idx),
                _ => UiAction::None,
            };
        }

        // Right-click on any tab opens the Rename Tab modal.
        if button == MouseButton::Right {
            if let Some(HitTarget::Tab(idx)) = hit {
                self.open_rename_tab_modal(idx);
            }
            return UiAction::None;
        }

        if button != MouseButton::Left {
            return UiAction::None;
        }

        match hit {
            Some(HitTarget::Tab(idx)) => {
                let now = Instant::now();
                let is_double = self.last_tab_click.is_some_and(|(prev, t)| {
                    prev == idx && now.duration_since(t) <= DOUBLE_CLICK_WINDOW
                });
                self.last_tab_click = Some((idx, now));
                if is_double {
                    self.last_tab_click = None;
                    self.open_rename_tab_modal(idx);
                    UiAction::None
                } else {
                    UiAction::SwitchTab(idx)
                }
            }
            Some(HitTarget::CloseTab(idx)) => UiAction::CloseTabAt(idx),
            Some(HitTarget::NewTab) => UiAction::NewTab,
            Some(HitTarget::OpenSessions) => {
                if !self.is_busy() {
                    self.open_session_modal();
                }
                UiAction::None
            }
            Some(HitTarget::ApprovalApprove) => {
                self.pending_approval.take().map_or(UiAction::None, |a| {
                    UiAction::Send(UserCommand::Approve { tool_use_id: a.id })
                })
            }
            Some(HitTarget::ApprovalAlways) => {
                self.pending_approval.take().map_or(UiAction::None, |a| {
                    self.set_toast(format!("Allowed `{}` for this session", a.name));
                    UiAction::Send(UserCommand::ApproveSession { tool_use_id: a.id })
                })
            }
            Some(HitTarget::ApprovalDeny) => {
                self.pending_approval.take().map_or(UiAction::None, |a| {
                    UiAction::Send(UserCommand::Deny {
                        tool_use_id: a.id,
                        reason: Some("denied via mouse".to_string()),
                    })
                })
            }
            Some(HitTarget::ApprovalCancel) => {
                self.pending_approval = None;
                self.last_run_cancelled = true;
                UiAction::Send(UserCommand::Cancel)
            }
            Some(HitTarget::ModalItem(idx)) => self.click_modal_item(idx),
            Some(HitTarget::CommandPopupItem(idx)) => self.click_command_popup(idx),
            Some(HitTarget::FilePopupItem(idx)) => self.click_file_popup(idx),
            Some(HitTarget::FooterModel) => {
                self.open_model_modal();
                UiAction::None
            }
            Some(HitTarget::FooterReasoning) => {
                self.open_reasoning_modal();
                UiAction::None
            }
            Some(HitTarget::FooterMode) => {
                self.open_mode_modal();
                UiAction::None
            }
            Some(HitTarget::FooterPalette) => {
                self.open_command_palette();
                UiAction::None
            }
            Some(HitTarget::ScrollBottom) => {
                self.scroll_offset = 0;
                self.auto_scroll = true;
                UiAction::None
            }
            None => UiAction::None,
        }
    }

    fn handle_wheel(&mut self, up: bool) -> UiAction {
        if self.modal.is_some() {
            let code = if up { KeyCode::Up } else { KeyCode::Down };
            return self.handle_modal_key(KeyEvent::new(code, KeyModifiers::NONE));
        }
        let cmds = matching_commands(&self.input);
        if !cmds.is_empty() {
            if up {
                self.cmd_selected = self.cmd_selected.saturating_sub(1);
            } else {
                self.cmd_selected = (self.cmd_selected + 1).min(cmds.len().saturating_sub(1));
            }
            return UiAction::None;
        }
        if let Some((_, query)) = active_at_mention(&self.input, self.cursor) {
            let files = matching_files(&self.workspace_files, query);
            if !files.is_empty() {
                if up {
                    self.file_selected = self.file_selected.saturating_sub(1);
                } else {
                    self.file_selected =
                        (self.file_selected + 1).min(files.len().saturating_sub(1));
                }
                return UiAction::None;
            }
        }
        self.handle_mouse_scroll(up);
        UiAction::None
    }

    fn click_modal_item(&mut self, idx: usize) -> UiAction {
        match &mut self.modal {
            Some(
                ActiveModal::CommandPalette { selected, .. }
                | ActiveModal::ProviderPicker { selected, .. }
                | ActiveModal::WebSearchPicker { selected, .. }
                | ActiveModal::ThemePicker { selected, .. }
                | ActiveModal::SessionPicker { selected, .. }
                | ActiveModal::ModePicker { selected, .. }
                | ActiveModal::ReasoningPicker { selected, .. }
                | ActiveModal::SkillPicker { selected, .. }
                | ActiveModal::ModelPicker { selected, .. },
            ) => {
                *selected = idx;
                self.handle_modal_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE))
            }
            _ => UiAction::None,
        }
    }

    fn click_command_popup(&mut self, idx: usize) -> UiAction {
        let matches = matching_commands(&self.input);
        let Some(&cmd) = matches.get(idx) else {
            return UiAction::None;
        };
        if cmd.takes_args {
            self.set_input(format!("{} ", cmd.name));
            UiAction::None
        } else {
            self.clear_input();
            execute_slash_command(self, cmd.name)
        }
    }

    fn click_file_popup(&mut self, idx: usize) -> UiAction {
        let Some((at_idx, query)) = active_at_mention(&self.input, self.cursor) else {
            return UiAction::None;
        };
        let matches = matching_files(&self.workspace_files, query);
        let Some(&chosen) = matches.get(idx) else {
            return UiAction::None;
        };
        let replacement = format!("@{chosen} ");
        self.input.replace_range(at_idx..self.cursor, &replacement);
        self.cursor = at_idx + replacement.len();
        self.file_selected = 0;
        UiAction::None
    }
}
