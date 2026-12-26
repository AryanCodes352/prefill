use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::widgets::Block;

use crate::tui::app::AppState;
use crate::tui::commands::matching_commands;
use crate::tui::files_picker::{active_at_mention, matching_files, render_file_popup};
use crate::tui::render_chrome::{render_footer, render_top_chrome};
use crate::tui::render_feed::render_transcript;
use crate::tui::render_modal::render_modal;
use crate::tui::render_panels::{
    approval_height, composer_height, render_approval, render_command_popup, render_composer,
    render_queue_tray,
};
use crate::tui::theme::active_theme;

const MAX_CONTENT_WIDTH: u16 = 104;

/// Draws the calm, mouse-interactive `ruy` TUI frame and populates `app.hit_map`.
pub fn draw(frame: &mut Frame<'_>, app: &AppState) {
    let t = active_theme();
    let area = frame.area();
    frame.render_widget(Block::default().style(Style::new().bg(t.bg_canvas)), area);

    let mut hit_map = app.hit_map.borrow_mut();
    hit_map.clear();

    let col = centered_column(area);
    let queue_h = if app.queue.is_empty() {
        0
    } else {
        (app.queue.len().min(3) + 1) as u16
    };
    let approval_h = app
        .pending_approval
        .as_ref()
        .map_or(0, |a| approval_height(a, col.width));
    let composer_h = composer_height(&app.input, col.width);

    let mut constraints = vec![
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(4),
    ];
    if queue_h > 0 {
        constraints.push(Constraint::Length(queue_h));
    }
    if approval_h > 0 {
        constraints.push(Constraint::Length(approval_h));
    }
    constraints.extend([Constraint::Length(composer_h), Constraint::Length(1)]);

    let rows = Layout::vertical(constraints).split(col);
    render_top_chrome(frame, rows[0], rows[1], app, &mut hit_map);
    render_transcript(frame, rows[2], app);
    let mut next = 3;

    if queue_h > 0 {
        render_queue_tray(frame, rows[next], app);
        next += 1;
    }
    if let Some(approval) = &app.pending_approval {
        render_approval(frame, rows[next], approval, &mut hit_map);
        next += 1;
    }
    let composer_area = rows[next];
    render_composer(frame, composer_area, app);
    render_footer(frame, rows[next + 1], app, &mut hit_map);

    // Floating `/` or `@file` autocomplete anchored cleanly above the composer.
    let cmd_matches = matching_commands(&app.input);
    if !cmd_matches.is_empty() && app.modal.is_none() {
        let h = (cmd_matches.len().min(7) + 2) as u16;
        let y = composer_area.y.saturating_sub(h);
        let popup_area = Rect::new(composer_area.x, y, composer_area.width, h);
        render_command_popup(
            frame,
            popup_area,
            &cmd_matches,
            app.cmd_selected,
            &mut hit_map,
        );
    } else if app.modal.is_none()
        && let Some((_, query)) = active_at_mention(&app.input, app.cursor)
    {
        let file_matches = matching_files(&app.workspace_files, query);
        if !file_matches.is_empty() {
            let h = (file_matches.len().min(7) + 2) as u16;
            let y = composer_area.y.saturating_sub(h);
            let popup_area = Rect::new(composer_area.x, y, composer_area.width, h);
            render_file_popup(
                frame,
                popup_area,
                &file_matches,
                app.file_selected,
                &mut hit_map,
            );
        }
    }

    if let Some(modal) = &app.modal {
        render_modal(frame, modal, app, &mut hit_map);
    }
}

fn centered_column(area: Rect) -> Rect {
    if area.width > MAX_CONTENT_WIDTH + 4 {
        let x = area.x + (area.width - MAX_CONTENT_WIDTH) / 2;
        Rect::new(x, area.y, MAX_CONTENT_WIDTH, area.height)
    } else if area.width > 4 {
        Rect::new(area.x + 1, area.y, area.width - 2, area.height)
    } else {
        area
    }
}

#[cfg(test)]
mod tests {
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    use super::draw;
    use crate::engine::permissions::RiskLevel;
    use crate::engine::state::{AgentEvent, AgentState};
    use crate::tui::app::AppState;
    use crate::types::ReasoningEffort;

    fn render_to_string(app: &AppState) -> String {
        let mut terminal = Terminal::new(TestBackend::new(110, 32)).unwrap();
        terminal.draw(|frame| draw(frame, app)).unwrap();
        let buf = terminal.backend().buffer();
        (0..buf.area.height)
            .map(|y| {
                (0..buf.area.width)
                    .map(|x| buf[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn renders_splash_streaming_queue_commands_and_approval() {
        let mut app = AppState::new(
            "anthropic",
            "claude-sonnet-4-6",
            "prefill-ruy",
            ReasoningEffort::Medium,
        );
        let idle = render_to_string(&app);
        assert!(idle.contains("claude-sonnet-4-6") && idle.contains("ready"));

        app.input = "/st".into();
        app.cursor = 3;
        let popup = render_to_string(&app);
        assert!(popup.contains("/steer"));

        app.input.clear();
        app.cursor = 0;
        app.queue.push_back("Next task".into());
        app.handle_agent_event(AgentEvent::StateChanged(AgentState::Streaming));
        app.handle_agent_event(AgentEvent::ThinkingDelta("thinking...".into()));
        app.handle_agent_event(AgentEvent::TextDelta("Use `cargo test`".into()));
        let streaming = render_to_string(&app);
        assert!(streaming.contains("streaming") && streaming.contains("queued (1)"));

        app.handle_agent_event(AgentEvent::ApprovalRequired {
            id: "c1".into(),
            name: "edit_file".into(),
            risk: RiskLevel::Destructive,
            preview: "bash: rm -rf tmp\n-old\n+new".into(),
        });
        let approval = render_to_string(&app);
        assert!(approval.contains("DESTRUCTIVE") && approval.contains("Approve"));

        app.open_command_palette();
        assert!(render_to_string(&app).contains("COMMANDS"));
        app.open_provider_modal();
        assert!(render_to_string(&app).contains("PROVIDERS"));
        app.open_model_modal();
        assert!(render_to_string(&app).contains("MODELS"));
        app.open_key_modal("anthropic");
        assert!(render_to_string(&app).contains("API KEY"));
        app.modal = None;

        for idx in 1..=3 {
            app.feed.push(crate::tui::app::FeedItem::Tool {
                id: format!("t{idx}"),
                name: "read_file".into(),
                done: true,
                is_error: false,
                preview: format!("file{idx}.rs"),
                started_at: None,
                duration_ms: Some(10),
            });
        }
        assert!(render_to_string(&app).contains("3 tools"));
        app.show_all_tools = true;
        assert!(render_to_string(&app).contains("file3.rs"));
    }
}
