use crate::engine::state::UserCommand;
use crate::tui::app::{AppState, FeedItem, UiAction};
use crate::tui::commands_extra::{
    handle_mode_cmd, handle_rename_cmd, handle_rewind_cmd, handle_sessions_cmd,
    handle_skill_load_cmd, handle_skills_cmd, handle_tab_cmd,
};
use crate::types::ReasoningEffort;

/// Metadata for a slash command shown in the interactive `/` palette.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlashCommand {
    pub name: &'static str,
    pub usage: &'static str,
    pub description: &'static str,
    pub takes_args: bool,
}

pub const SLASH_COMMANDS: &[SlashCommand] = &[
    SlashCommand {
        name: "/provider",
        usage: "/provider [name]",
        description: "Pick or switch LLM provider (anthropic, openai, gemini…)",
        takes_args: false,
    },
    SlashCommand {
        name: "/model",
        usage: "/model [id]",
        description: "Pick or enter a model ID for the active provider",
        takes_args: false,
    },
    SlashCommand {
        name: "/key",
        usage: "/key [api_key]",
        description: "Set & save API key to ~/.config/ruy/.env",
        takes_args: false,
    },
    SlashCommand {
        name: "/web",
        usage: "/web [provider|off]",
        description: "Configure internet search (tavily, brave, exa, serper)",
        takes_args: false,
    },
    SlashCommand {
        name: "/theme",
        usage: "/theme [name]",
        description: "Switch light or dark TUI theme (10 built-in themes)",
        takes_args: false,
    },
    SlashCommand {
        name: "/copy",
        usage: "/copy [code]",
        description: "Copy last response (or last code block) via OSC 52 (Ctrl+Y)",
        takes_args: false,
    },
    SlashCommand {
        name: "/tools",
        usage: "/tools",
        description: "Toggle compact vs. expanded tool call rows (Ctrl+O)",
        takes_args: false,
    },
    SlashCommand {
        name: "/steer",
        usage: "/steer <msg>",
        description: "Inject steering guidance into active run (or Alt+S)",
        takes_args: true,
    },
    SlashCommand {
        name: "/queue",
        usage: "/queue [clear]",
        description: "Inspect or clear queued follow-up prompts",
        takes_args: true,
    },
    SlashCommand {
        name: "/reasoning",
        usage: "/reasoning [level]",
        description: "Pick reasoning/thinking level (off, low, medium, high)",
        takes_args: false,
    },
    SlashCommand {
        name: "/mode",
        usage: "/mode [name]",
        description: "Pick agent mode (plan, ask, build, auto) or Alt+M",
        takes_args: false,
    },
    SlashCommand {
        name: "/rewind",
        usage: "/rewind [n]",
        description: "Restore files & history to n turns ago (default 1)",
        takes_args: false,
    },
    SlashCommand {
        name: "/skills",
        usage: "/skills",
        description: "List discovered SKILL.md skills",
        takes_args: false,
    },
    SlashCommand {
        name: "/skill",
        usage: "/skill <name>",
        description: "Load a skill into the conversation",
        takes_args: true,
    },
    SlashCommand {
        name: "/sessions",
        usage: "/sessions",
        description: "Browse and resume saved sessions interactively",
        takes_args: false,
    },
    SlashCommand {
        name: "/new",
        usage: "/new",
        description: "Open a new concurrent tab (or press Alt+T)",
        takes_args: false,
    },
    SlashCommand {
        name: "/tab",
        usage: "/tab <n>",
        description: "Switch to tab n (or Alt+1..9, Alt+[ / Alt+])",
        takes_args: true,
    },
    SlashCommand {
        name: "/close",
        usage: "/close",
        description: "Close the current tab (or press Alt+W)",
        takes_args: false,
    },
    SlashCommand {
        name: "/rename",
        usage: "/rename [title]",
        description: "Rename current tab (or double/right-click tab, Alt+R)",
        takes_args: false,
    },
    SlashCommand {
        name: "/thinking",
        usage: "/thinking",
        description: "Toggle expanded thinking blocks (Ctrl+T)",
        takes_args: false,
    },
    SlashCommand {
        name: "/compact",
        usage: "/compact",
        description: "Compact conversation context now",
        takes_args: false,
    },
    SlashCommand {
        name: "/clear",
        usage: "/clear",
        description: "Clear transcript and reset conversation",
        takes_args: false,
    },
    SlashCommand {
        name: "/help",
        usage: "/help",
        description: "Show keybindings and slash commands",
        takes_args: false,
    },
    SlashCommand {
        name: "/quit",
        usage: "/quit",
        description: "Exit ruy cleanly",
        takes_args: false,
    },
];

const HELP_SUMMARY: &str = "\
Keys: Enter send/queue · Alt+S steer · Alt+M mode · Alt+T new tab · Alt+W close tab · Alt+1..9 switch tab · \
Shift+Tab reason · Ctrl+Y copy · Ctrl+O tools · Ctrl+T thinking · Esc/Ctrl+C cancel\n\
Setup: /provider [name]  /model [id]  /key [api_key]  /mode <ask|auto-edit|plan|auto>  /reasoning <off|low|medium|high>\n\
Flow:  /sessions  /new  /tab <n>  /close  /skills  /skill <name>  /rewind [n]  /compact  /clear  !cmd  @file  /quit";

/// Returns matching slash commands when the composer is actively completing a `/` command.
pub fn matching_commands(input: &str) -> Vec<&'static SlashCommand> {
    if !input.starts_with('/') || input.contains(' ') || input.contains('\n') {
        return Vec::new();
    }
    let query = input.to_ascii_lowercase();
    SLASH_COMMANDS
        .iter()
        .filter(|cmd| cmd.name.starts_with(&query))
        .collect()
}

/// Executes a slash command against `AppState` and returns any outbound `UiAction`.
pub fn execute_slash_command(app: &mut AppState, raw: &str) -> UiAction {
    let trimmed = raw.trim();
    let (cmd, arg) = match trimmed.split_once(char::is_whitespace) {
        Some((c, rest)) => (c, rest.trim()),
        None => (trimmed, ""),
    };

    match cmd {
        "/help" => {
            app.feed.push(FeedItem::System(HELP_SUMMARY.to_string()));
            UiAction::None
        }
        "/quit" | "/exit" => UiAction::Quit,
        "/theme" => {
            if arg.is_empty() {
                app.open_theme_modal();
                UiAction::None
            } else {
                app.apply_theme_switch(arg, true)
            }
        }
        "/copy" => app.copy_last_response(arg.eq_ignore_ascii_case("code")),
        "/tools" => {
            app.toggle_tools();
            UiAction::None
        }
        "/provider" => {
            if arg.is_empty() {
                app.open_provider_modal();
                UiAction::None
            } else {
                app.apply_provider_switch(arg)
            }
        }
        "/model" => {
            if arg.is_empty() {
                app.open_model_modal();
                UiAction::None
            } else {
                app.apply_model_switch(arg)
            }
        }
        "/key" => {
            if arg.is_empty() {
                let provider = app.provider.clone();
                app.open_key_modal(&provider);
                UiAction::None
            } else {
                let provider = app.provider.clone();
                app.apply_api_key(&provider, arg, true)
            }
        }
        "/web" => {
            if arg.is_empty() {
                app.open_web_modal();
                UiAction::None
            } else if arg.eq_ignore_ascii_case("off") {
                app.web_provider = None;
                app.set_toast("Internet search disabled");
                UiAction::Send(UserCommand::SetWebSearch(None))
            } else {
                app.apply_web_provider(arg)
            }
        }
        "/thinking" => {
            app.toggle_thinking();
            UiAction::None
        }
        "/steer" => {
            if arg.is_empty() {
                app.set_toast("Usage: /steer <guidance> (or press Alt+S while busy)");
                return UiAction::None;
            }
            app.dispatch_steer(arg.to_string())
        }
        "/queue" => handle_queue_cmd(app, arg),
        "/reasoning" => handle_reasoning_cmd(app, arg),
        "/mode" => handle_mode_cmd(app, arg),
        "/rewind" => handle_rewind_cmd(app, arg),
        "/skills" => handle_skills_cmd(app),
        "/skill" => handle_skill_load_cmd(app, arg),
        "/sessions" => handle_sessions_cmd(app),
        "/new" => UiAction::NewTab,
        "/close" => UiAction::CloseTab,
        "/rename" => handle_rename_cmd(app, arg),
        "/tab" => handle_tab_cmd(app, arg),
        "/compact" => {
            if app.is_busy() {
                app.set_toast("Wait for current turn to finish before /compact");
                return UiAction::None;
            }
            app.set_toast("Compacting context…");
            UiAction::Send(UserCommand::Compact)
        }
        "/clear" => {
            if app.is_busy() {
                app.set_toast("Cancel the active run before /clear");
                return UiAction::None;
            }
            app.feed.clear();
            app.queue.clear();
            app.scroll_offset = 0;
            app.auto_scroll = true;
            app.set_toast("Conversation cleared");
            UiAction::Send(UserCommand::Clear)
        }
        _ => {
            app.set_toast(format!("Unknown command: {cmd} (try /help)"));
            UiAction::None
        }
    }
}

fn handle_queue_cmd(app: &mut AppState, arg: &str) -> UiAction {
    if arg.eq_ignore_ascii_case("clear") {
        let count = app.queue.len();
        app.queue.clear();
        app.set_toast(format!("Cleared {count} queued prompt(s)"));
        return UiAction::None;
    }
    if app.queue.is_empty() {
        app.feed
            .push(FeedItem::System("Queue is empty.".to_string()));
    } else {
        let listing = app
            .queue
            .iter()
            .enumerate()
            .map(|(i, item)| format!("  [{}] {}", i + 1, item))
            .collect::<Vec<_>>()
            .join("\n");
        app.feed.push(FeedItem::System(format!(
            "Queued prompts ({}):\n{listing}",
            app.queue.len()
        )));
    }
    UiAction::None
}

fn handle_reasoning_cmd(app: &mut AppState, arg: &str) -> UiAction {
    if arg.is_empty() {
        app.open_reasoning_modal();
        return UiAction::None;
    }
    match ReasoningEffort::parse(arg) {
        Ok(effort) => app.apply_reasoning_choice(effort),
        Err(_) => {
            app.set_toast("Expected: /reasoning off|low|medium|high");
            UiAction::None
        }
    }
}
