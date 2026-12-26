mod app;
mod app_events;
mod clipboard;
mod commands;
mod commands_extra;
mod composer;
mod files_picker;
mod input;
mod markdown;
mod markdown_table;
mod math;
mod mouse;
mod palettes;
mod palettes_light;
mod pickers;
mod render;
mod render_chrome;
mod render_feed;
mod render_feed_helpers;
mod render_modal;
mod render_modal_extra;
mod render_panels;
mod setup;
mod setup_filters;
mod syntax;
mod tab_state;
mod tabs;
mod theme;

use std::io;
use std::path::PathBuf;
use std::time::Duration;

use crossterm::event::{
    self, DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture,
    Event, KeyEventKind,
};
use crossterm::execute;
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use tokio::runtime::Runtime;
use tokio::sync::mpsc;

use crate::cli::CliArgs;
use crate::config::Config;
use crate::config_store::load_env_map;
use crate::engine::permissions::PermissionMode;
use crate::engine::state::UserCommand;
use crate::error::RuyError;
use crate::session::{latest_session_path, resolve_resume_path};
use crate::skills::SkillRegistry;
use crate::tui::app::{AppState, FeedItem, UiAction};
use crate::tui::clipboard::copy_osc52;
use crate::tui::files_picker::index_workspace_files;
use crate::tui::tabs::{TabManager, TabSpawnSpec};

const BUSY_POLL_INTERVAL: Duration = Duration::from_millis(80);
const IDLE_POLL_INTERVAL: Duration = Duration::from_millis(250);
const SHUTDOWN_TIMEOUT: Duration = Duration::from_millis(200);

/// RAII guard that always restores raw mode, paste mode, and alternate screen.
/// Mouse capture is intentionally NOT enabled so native terminal click-and-drag
/// text selection and copy (Cmd+C / Ctrl+Shift+C) work out of the box.
struct TerminalGuard;

impl TerminalGuard {
    fn new() -> Result<Self, RuyError> {
        enable_raw_mode()
            .map_err(|err| RuyError::Config(format!("failed to enable raw mode: {err}")))?;
        if let Err(err) = execute!(
            io::stdout(),
            EnterAlternateScreen,
            EnableBracketedPaste,
            EnableMouseCapture
        ) {
            let _ = disable_raw_mode();
            return Err(RuyError::Config(format!(
                "failed to enter alternate screen: {err}"
            )));
        }
        Ok(Self)
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = execute!(
            io::stdout(),
            DisableMouseCapture,
            DisableBracketedPaste,
            LeaveAlternateScreen
        );
        let _ = disable_raw_mode();
    }
}

/// Launches the full-screen multi-tab interactive TUI.
pub fn run_tui(args: &CliArgs, config: Option<&Config>) -> Result<u8, RuyError> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|err| RuyError::Config(format!("failed to start async runtime: {err}")))?;

    let cwd = std::env::current_dir()
        .map_err(|err| RuyError::Config(format!("failed to read current directory: {err}")))?;
    let workspace_name = cwd
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("workspace")
        .to_string();

    let env_map = load_env_map();
    if let Some(saved_theme) = env_map.get("RUY_THEME") {
        let _ = theme::set_theme_by_name(saved_theme);
    }
    let sandbox_bash = args.sandbox || std::env::var("RUY_SANDBOX").as_deref() == Ok("1");
    let permission_mode = match &args.permission_mode {
        Some(raw) => PermissionMode::parse(raw)?,
        None => PermissionMode::Interactive,
    };
    let skills = if args.no_instructions {
        SkillRegistry::default()
    } else {
        SkillRegistry::discover(&cwd)
    };
    let resume_path = if let Some(target) = &args.resume {
        Some(resolve_resume_path(target).map_err(RuyError::Config)?)
    } else if args.continue_session {
        latest_session_path()
    } else {
        None
    };

    let spec = TabSpawnSpec {
        args: args.clone(),
        config: config.cloned(),
        workspace_files: index_workspace_files(&cwd),
        cwd,
        workspace_name,
        env_map,
        skills,
        permission_mode,
        sandbox_bash,
    };
    let mut tabs = TabManager::new(spec);
    let explicit_session = args.session.as_ref().map(PathBuf::from);
    tabs.restore_or_init(&runtime, resume_path, explicit_session)?;

    let loop_result = run_event_loop(&mut tabs, &runtime);
    tabs.shutdown_all();
    runtime.shutdown_timeout(SHUTDOWN_TIMEOUT);

    loop_result?;
    Ok(0)
}

fn run_event_loop(tabs: &mut TabManager, runtime: &Runtime) -> Result<(), RuyError> {
    let _guard = TerminalGuard::new()?;
    let backend = CrosstermBackend::new(io::stdout());
    let mut terminal = Terminal::new(backend)
        .map_err(|err| RuyError::Config(format!("failed to initialize terminal: {err}")))?;
    let mut dirty = true;

    loop {
        if tabs.poll_all() {
            dirty = true;
        }

        if dirty || tabs.any_busy() {
            if tabs.active_tab().app.needs_clear {
                let _ = terminal.clear();
                tabs.active_tab_mut().app.needs_clear = false;
            }
            let active = tabs.active_tab();
            terminal
                .draw(|frame| render::draw(frame, &active.app))
                .map_err(|err| RuyError::Config(format!("terminal draw failed: {err}")))?;
            dirty = false;
        }

        let poll_timeout = if tabs.any_busy() {
            BUSY_POLL_INTERVAL
        } else {
            IDLE_POLL_INTERVAL
        };
        let ready = event::poll(poll_timeout)
            .map_err(|err| RuyError::Config(format!("terminal event poll failed: {err}")))?;
        if ready {
            let ev = event::read()
                .map_err(|err| RuyError::Config(format!("terminal event read failed: {err}")))?;
            match ev {
                Event::Key(key) if key.kind == KeyEventKind::Press => {
                    dirty = true;
                    let action = tabs.active_tab_mut().app.handle_key(key);
                    if dispatch_ui_action(tabs, runtime, action) {
                        break;
                    }
                }
                Event::Mouse(mouse) => {
                    let action = tabs.active_tab_mut().app.handle_mouse(mouse);
                    dirty = true;
                    if dispatch_ui_action(tabs, runtime, action) {
                        break;
                    }
                }
                Event::Paste(text) => {
                    tabs.active_tab_mut().app.paste_text(&text);
                    dirty = true;
                }
                Event::Resize(_, _) => {
                    dirty = true;
                }
                _ => {}
            }
        }

        if tabs.active_tab_mut().app.advance_tick() {
            dirty = true;
        }
    }

    Ok(())
}

fn dispatch_ui_action(tabs: &mut TabManager, runtime: &Runtime, action: UiAction) -> bool {
    match action {
        UiAction::None => {}
        UiAction::Send(cmd) => {
            let mut should_save = false;
            {
                let tab = tabs.active_tab_mut();
                match &cmd {
                    UserCommand::LoadSession { path, .. } => {
                        tab.custom_title = false;
                        tab.session_path = Some(path.clone());
                        should_save = true;
                    }
                    UserCommand::SetPermissionMode(_) | UserCommand::SetReasoning(_) => {
                        should_save = true;
                    }
                    _ => {}
                }
                send_cmd(&mut tab.app, &tab.cmd_tx, cmd);
            }
            if should_save {
                tabs.save_state();
            }
        }
        UiAction::Copy(text) => {
            if let Err(err) = copy_osc52(&text) {
                tabs.active_tab_mut()
                    .app
                    .set_toast(format!("Copy failed: {err}"));
            }
        }
        UiAction::NewTab => {
            if let Err(err) = tabs.spawn_tab(runtime, None, None) {
                tabs.active_tab_mut()
                    .app
                    .set_toast(format!("New tab failed: {err}"));
            }
        }
        UiAction::CloseTab => return tabs.close_active(),
        UiAction::CloseTabAt(idx) => return tabs.close_at(idx),
        UiAction::RenameTab(idx, title) => tabs.rename_tab(idx, title),
        UiAction::SwitchTab(idx) => tabs.switch_to(idx),
        UiAction::NextTab => tabs.next_tab(),
        UiAction::PrevTab => tabs.prev_tab(),
        UiAction::Quit => return true,
    }
    false
}

fn send_cmd(app: &mut AppState, cmd_tx: &mpsc::Sender<UserCommand>, cmd: UserCommand) {
    if let Err(err) = cmd_tx.try_send(cmd) {
        app.feed
            .push(FeedItem::System(format!("command queue error: {err}")));
    }
}
