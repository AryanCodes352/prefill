use std::time::Instant;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::engine::state::UserCommand;
use crate::tui::app::{AppState, FeedItem, UiAction};
use crate::tui::commands::{execute_slash_command, matching_commands};
use crate::tui::composer::{
    move_cursor_vertical, next_char_boundary, next_word_boundary, prev_char_boundary,
    prev_word_boundary,
};
use crate::tui::files_picker::{build_prompt_blocks, handle_file_popup_key, run_inline_shell};

const SCROLL_STEP: u16 = 6;

impl AppState {
    /// Processes a terminal key event and returns the resulting `UiAction`.
    pub fn handle_key(&mut self, key: KeyEvent) -> UiAction {
        if self.modal.is_some() {
            return self.handle_modal_key(key);
        }
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let alt = key.modifiers.contains(KeyModifiers::ALT);
        let shift = key.modifiers.contains(KeyModifiers::SHIFT);

        if key.code == KeyCode::PageUp
            || (ctrl && key.code == KeyCode::Char('u') && self.input.is_empty())
        {
            self.scroll_lines(true, SCROLL_STEP);
            return UiAction::None;
        }
        if key.code == KeyCode::PageDown || (ctrl && key.code == KeyCode::Char('d')) {
            self.scroll_lines(false, SCROLL_STEP);
            return UiAction::None;
        }
        if ctrl && key.code == KeyCode::Char('g') {
            self.scroll_offset = 0;
            self.auto_scroll = true;
            return UiAction::None;
        }
        if ctrl && key.code == KeyCode::Char('t') {
            self.toggle_thinking();
            return UiAction::None;
        }
        if ctrl && key.code == KeyCode::Char('o') {
            self.toggle_tools();
            return UiAction::None;
        }
        if ctrl && key.code == KeyCode::Char('y') {
            return self.copy_last_response(false);
        }
        if ctrl && key.code == KeyCode::Char('p') {
            self.open_command_palette();
            return UiAction::None;
        }
        if alt {
            match key.code {
                KeyCode::Char('m') => return self.cycle_permission_mode(),
                KeyCode::Char('t') => return UiAction::NewTab,
                KeyCode::Char('w') => return UiAction::CloseTab,
                KeyCode::Char('r') => {
                    let i = self.tab_badges.iter().position(|b| b.active).unwrap_or(0);
                    self.open_rename_tab_modal(i);
                    return UiAction::None;
                }
                KeyCode::Char(']') => return UiAction::NextTab,
                KeyCode::Char('[') => return UiAction::PrevTab,
                KeyCode::Char(c @ '1'..='9') => {
                    return UiAction::SwitchTab((c as u8 - b'1') as usize);
                }
                _ => {}
            }
        }
        if key.code == KeyCode::BackTab {
            return self.cycle_reasoning();
        }
        if self.pending_approval.is_some() {
            return self.handle_approval_key(key, ctrl, alt);
        }
        if ctrl && key.code == KeyCode::Char('c') {
            return if self.is_busy() {
                self.last_run_cancelled = true;
                UiAction::Send(UserCommand::Cancel)
            } else {
                UiAction::Quit
            };
        }
        if (alt || ctrl) && key.code == KeyCode::Char('s') {
            return self.submit_as_steer();
        }
        if alt && key.code == KeyCode::Up && self.input.is_empty() {
            if let Some(last) = self.queue.pop_back() {
                self.set_input(last);
                self.set_toast("Popped queued prompt to edit");
            }
            return UiAction::None;
        }

        if let Some(action) = self.handle_command_popup_key(key.code) {
            return action;
        }
        if let Some(action) = handle_file_popup_key(self, key.code) {
            return action;
        }

        self.handle_composer_key(key.code, ctrl, alt, shift)
    }

    pub(crate) fn copy_last_response(&mut self, code_only: bool) -> UiAction {
        match self.last_assistant_text(code_only) {
            Some(text) => {
                let label = if code_only {
                    "Copied last code block"
                } else {
                    "Copied last response"
                };
                self.set_toast(label);
                UiAction::Copy(text)
            }
            None => {
                let msg = if code_only {
                    "No code block found in last response"
                } else {
                    "No assistant response to copy yet"
                };
                self.set_toast(msg);
                UiAction::None
            }
        }
    }

    fn handle_command_popup_key(&mut self, code: KeyCode) -> Option<UiAction> {
        let matches = matching_commands(&self.input);
        if matches.is_empty() {
            return None;
        }
        match code {
            KeyCode::Up => {
                self.cmd_selected = self.cmd_selected.saturating_sub(1);
                Some(UiAction::None)
            }
            KeyCode::Down => {
                self.cmd_selected = (self.cmd_selected + 1).min(matches.len() - 1);
                Some(UiAction::None)
            }
            KeyCode::Tab => {
                let chosen = matches[self.cmd_selected.min(matches.len() - 1)];
                let mut filled = chosen.name.to_string();
                if chosen.takes_args {
                    filled.push(' ');
                }
                self.set_input(filled);
                Some(UiAction::None)
            }
            KeyCode::Esc => {
                self.clear_input();
                Some(UiAction::None)
            }
            _ => None,
        }
    }

    fn handle_composer_key(
        &mut self,
        code: KeyCode,
        ctrl: bool,
        alt: bool,
        shift: bool,
    ) -> UiAction {
        match code {
            KeyCode::Esc if self.is_busy() => {
                self.last_run_cancelled = true;
                UiAction::Send(UserCommand::Cancel)
            }
            KeyCode::Up => {
                if let Some(next) = move_cursor_vertical(&self.input, self.cursor, true) {
                    self.cursor = next;
                } else {
                    self.cycle_history(true);
                }
                UiAction::None
            }
            KeyCode::Down => {
                if let Some(next) = move_cursor_vertical(&self.input, self.cursor, false) {
                    self.cursor = next;
                } else {
                    self.cycle_history(false);
                }
                UiAction::None
            }
            KeyCode::Left if alt || ctrl => {
                self.cursor = prev_word_boundary(&self.input, self.cursor);
                UiAction::None
            }
            KeyCode::Right if alt || ctrl => {
                self.cursor = next_word_boundary(&self.input, self.cursor);
                UiAction::None
            }
            KeyCode::Left => {
                self.cursor = prev_char_boundary(&self.input, self.cursor);
                UiAction::None
            }
            KeyCode::Right => {
                self.cursor = next_char_boundary(&self.input, self.cursor);
                UiAction::None
            }
            KeyCode::Home => {
                self.cursor = 0;
                UiAction::None
            }
            KeyCode::End => {
                self.cursor = self.input.len();
                UiAction::None
            }
            KeyCode::Char('a') if ctrl => {
                self.cursor = 0;
                UiAction::None
            }
            KeyCode::Char('e') if ctrl => {
                self.cursor = self.input.len();
                UiAction::None
            }
            KeyCode::Char('u') if ctrl => {
                self.input.drain(..self.cursor);
                self.cursor = 0;
                UiAction::None
            }
            KeyCode::Char('w') if ctrl => {
                let idx = prev_word_boundary(&self.input, self.cursor);
                self.input.drain(idx..self.cursor);
                self.cursor = idx;
                UiAction::None
            }
            KeyCode::Char('k') if ctrl => {
                self.input.truncate(self.cursor);
                UiAction::None
            }
            KeyCode::Enter if alt || shift => {
                self.insert_char('\n');
                UiAction::None
            }
            KeyCode::Enter => self.submit_input(),
            KeyCode::Backspace => {
                self.delete_char_before();
                UiAction::None
            }
            KeyCode::Delete => {
                self.delete_char_at();
                UiAction::None
            }
            KeyCode::Char(ch) if !ctrl && !alt => {
                self.insert_char(ch);
                UiAction::None
            }
            _ => UiAction::None,
        }
    }

    fn handle_approval_key(&mut self, key: KeyEvent, ctrl: bool, alt: bool) -> UiAction {
        if key.code == KeyCode::Esc || (ctrl && key.code == KeyCode::Char('c')) {
            self.pending_approval = None;
            self.last_run_cancelled = true;
            return UiAction::Send(UserCommand::Cancel);
        }
        match key.code {
            KeyCode::Char('y' | 'Y') if !ctrl && !alt => {
                self.pending_approval.take().map_or(UiAction::None, |a| {
                    UiAction::Send(UserCommand::Approve { tool_use_id: a.id })
                })
            }
            KeyCode::Char('a' | 'A') if !ctrl && !alt => {
                self.pending_approval.take().map_or(UiAction::None, |a| {
                    self.set_toast(format!("Allowed `{}` for this session", a.name));
                    UiAction::Send(UserCommand::ApproveSession { tool_use_id: a.id })
                })
            }
            KeyCode::Char('n' | 'N') if !ctrl && !alt => {
                let reason = Some("denied in TUI".to_string());
                self.pending_approval.take().map_or(UiAction::None, |a| {
                    UiAction::Send(UserCommand::Deny {
                        tool_use_id: a.id,
                        reason,
                    })
                })
            }
            _ => UiAction::None,
        }
    }

    fn submit_as_steer(&mut self) -> UiAction {
        let text = self.input.trim().to_string();
        if text.is_empty() {
            return UiAction::None;
        }
        self.clear_input();
        self.dispatch_steer(text)
    }

    fn submit_input(&mut self) -> UiAction {
        let matches = matching_commands(&self.input);
        let raw = if !matches.is_empty() && !matches.iter().any(|c| c.name == self.input.trim()) {
            let chosen = matches[self.cmd_selected.min(matches.len() - 1)];
            if chosen.takes_args {
                self.set_input(format!("{} ", chosen.name));
                return UiAction::None;
            }
            chosen.name.to_string()
        } else {
            self.input.trim().to_string()
        };

        if raw.is_empty() {
            return UiAction::None;
        }
        self.clear_input();

        if raw.starts_with('/') {
            return execute_slash_command(self, &raw);
        }
        if let Some(shell_cmd) = raw.strip_prefix('!') {
            let output = run_inline_shell(&self.workspace_root, shell_cmd);
            self.feed.push(FeedItem::System(output));
            return UiAction::None;
        }

        if self.is_busy() {
            self.queue.push_back(raw);
            let n = self.queue.len();
            self.set_toast(format!("Queued #{n} · Alt+↑ edit · Alt+S steer"));
            return UiAction::None;
        }

        self.record_history(&raw);
        self.feed.push(FeedItem::User(raw.clone()));
        self.scroll_offset = 0;
        self.auto_scroll = true;
        self.run_started_at = Some(Instant::now());
        self.last_run_cancelled = false;
        let blocks = build_prompt_blocks(&self.workspace_root, &raw);
        if blocks.len() > 1 {
            UiAction::Send(UserCommand::PromptWithBlocks(blocks))
        } else {
            UiAction::Send(UserCommand::Prompt(raw))
        }
    }
}
