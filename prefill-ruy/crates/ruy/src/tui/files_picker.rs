use std::fs;
use std::path::Path;
use std::process::Command;

use crossterm::event::KeyCode;
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Paragraph};

use crate::image::{detect_media_type, load_image_block};
use crate::tui::app::{AppState, UiAction};
use crate::tui::mouse::{HitMap, HitTarget};
use crate::tui::theme::active_theme;
use crate::types::ContentBlock;

const MAX_INDEXED_FILES: usize = 400;
const SKIP_DIRS: &[&str] = &[
    ".git",
    "target",
    "node_modules",
    ".venv",
    "dist",
    "build",
    "__pycache__",
];

/// Walks `root` and returns sorted workspace-relative paths for `@file` autocomplete.
pub fn index_workspace_files(root: &Path) -> Vec<String> {
    let mut out = Vec::new();
    walk_dir(root, root, &mut out);
    out.sort();
    out
}

fn walk_dir(root: &Path, dir: &Path, out: &mut Vec<String>) {
    if out.len() >= MAX_INDEXED_FILES {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<_> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();
    for path in paths {
        if out.len() >= MAX_INDEXED_FILES {
            return;
        }
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if path.is_dir() {
            if SKIP_DIRS.contains(&name) {
                continue;
            }
            walk_dir(root, &path, out);
        } else if path.is_file()
            && let Ok(rel) = path.strip_prefix(root)
            && let Some(s) = rel.to_str()
        {
            out.push(s.to_string());
        }
    }
}

/// If the cursor is inside an `@token`, returns `(token_start_byte, query_without_at)`.
pub fn active_at_mention(input: &str, cursor: usize) -> Option<(usize, &str)> {
    let clamped = cursor.min(input.len());
    let before = &input[..clamped];
    let at_idx = before.rfind('@')?;
    if at_idx > 0 {
        let prev = before[..at_idx].chars().next_back()?;
        if !prev.is_whitespace() {
            return None;
        }
    }
    let query = &before[at_idx + 1..];
    if query.chars().any(char::is_whitespace) {
        return None;
    }
    Some((at_idx, query))
}

/// Returns up to 7 workspace files matching `query` (case-insensitive substring).
pub fn matching_files<'a>(files: &'a [String], query: &str) -> Vec<&'a str> {
    let q = query.to_ascii_lowercase();
    files
        .iter()
        .filter(|p| q.is_empty() || p.to_ascii_lowercase().contains(&q))
        .take(7)
        .map(String::as_str)
        .collect()
}

/// Extracts `@path/to/image.(png|jpg|gif|webp)` references into multimodal `ContentBlock`s.
pub fn build_prompt_blocks(workspace_root: &Path, text: &str) -> Vec<ContentBlock> {
    let mut blocks = vec![ContentBlock::Text {
        text: text.to_string(),
    }];
    for token in text.split_whitespace() {
        let Some(raw) = token.strip_prefix('@') else {
            continue;
        };
        let cleaned = raw.trim_end_matches([',', '.', ';', ')', ':']);
        if cleaned.is_empty() {
            continue;
        }
        let candidate = Path::new(cleaned);
        let full = if candidate.is_absolute() {
            candidate.to_path_buf()
        } else {
            workspace_root.join(candidate)
        };
        if full.is_file()
            && detect_media_type(&full).is_ok()
            && let Ok(img) = load_image_block(&full)
        {
            blocks.push(img);
        }
    }
    blocks
}

/// Runs a quick user-initiated `!command` in `workspace_root` and returns formatted output.
pub fn run_inline_shell(workspace_root: &Path, command: &str) -> String {
    let trimmed = command.trim();
    if trimmed.is_empty() {
        return "Usage: !<shell command>".to_string();
    }
    match Command::new("sh")
        .arg("-c")
        .arg(trimmed)
        .current_dir(workspace_root)
        .output()
    {
        Ok(out) => {
            let stdout = String::from_utf8_lossy(&out.stdout);
            let stderr = String::from_utf8_lossy(&out.stderr);
            let code = out.status.code().unwrap_or(-1);
            let mut combined = String::new();
            if !stdout.trim().is_empty() {
                combined.push_str(stdout.trim_end());
            }
            if !stderr.trim().is_empty() {
                if !combined.is_empty() {
                    combined.push_str("\n--- stderr ---\n");
                }
                combined.push_str(stderr.trim_end());
            }
            if combined.len() > 2000 {
                combined.truncate(2000);
                combined.push_str("\n…[truncated]");
            }
            if combined.is_empty() {
                format!("$ {trimmed}\n[exit code: {code}]")
            } else {
                format!("$ {trimmed}\n{combined}\n[exit code: {code}]")
            }
        }
        Err(err) => format!("$ {trimmed}\nerror: {err}"),
    }
}

/// Handles Up/Down/Tab navigation when the `@file` autocomplete popup is active.
pub fn handle_file_popup_key(app: &mut AppState, code: KeyCode) -> Option<UiAction> {
    let (at_idx, query) = active_at_mention(&app.input, app.cursor)?;
    let matches = matching_files(&app.workspace_files, query);
    if matches.is_empty() {
        return None;
    }
    match code {
        KeyCode::Up => {
            app.file_selected = app.file_selected.saturating_sub(1);
            Some(UiAction::None)
        }
        KeyCode::Down => {
            app.file_selected = (app.file_selected + 1).min(matches.len() - 1);
            Some(UiAction::None)
        }
        KeyCode::Tab => {
            let chosen = matches[app.file_selected.min(matches.len() - 1)].to_string();
            let replacement = format!("@{chosen} ");
            app.input.replace_range(at_idx..app.cursor, &replacement);
            app.cursor = at_idx + replacement.len();
            app.file_selected = 0;
            Some(UiAction::None)
        }
        _ => None,
    }
}

/// Renders the floating `@file` autocomplete popup above the composer.
pub fn render_file_popup(
    frame: &mut Frame<'_>,
    area: Rect,
    matches: &[&str],
    selected: usize,
    hit_map: &mut HitMap,
) {
    let t = active_theme();
    frame.render_widget(Clear, area);
    hit_map.popup_rect = Some(area);
    let chosen = selected.min(matches.len().saturating_sub(1));
    let mut lines = vec![Line::from(vec![
        Span::styled("│ ", Style::new().fg(t.border_active).bg(t.bg_surface)),
        Span::styled("files (@)", t.bold_primary().bg(t.bg_surface)),
        Span::styled(
            "  ↑↓ select · Click/Tab insert",
            t.dim_style().bg(t.bg_surface),
        ),
    ])];
    for (i, path) in matches.iter().take(7).enumerate() {
        let row_rect = Rect::new(area.x, area.y.saturating_add(i as u16 + 1), area.width, 1);
        hit_map.push(row_rect, HitTarget::FilePopupItem(i));
        let is_sel = i == chosen;
        let bg = if is_sel { t.bg_select } else { t.bg_surface };
        let marker = if is_sel { "▸ " } else { "  " };
        lines.push(Line::from(vec![
            Span::styled("│ ", Style::new().fg(t.border_active).bg(bg)),
            Span::styled(marker, Style::new().fg(t.accent).bg(bg)),
            Span::styled(
                (*path).to_string(),
                Style::new()
                    .fg(t.text_primary)
                    .bg(bg)
                    .add_modifier(if is_sel {
                        Modifier::BOLD
                    } else {
                        Modifier::empty()
                    }),
            ),
        ]));
    }
    frame.render_widget(
        Paragraph::new(lines).style(Style::new().bg(t.bg_surface)),
        area,
    );
}

#[cfg(test)]
mod tests {
    use super::{active_at_mention, matching_files};

    #[test]
    fn detects_at_mention_and_filters_files() {
        assert_eq!(active_at_mention("check @src/ma", 13), Some((6, "src/ma")));
        assert_eq!(active_at_mention("email a@b.com", 13), None);
        assert_eq!(active_at_mention("check @src/main.rs now", 22), None);

        let files = vec![
            "Cargo.toml".to_string(),
            "src/main.rs".to_string(),
            "src/lib.rs".to_string(),
        ];
        assert_eq!(matching_files(&files, "main"), vec!["src/main.rs"]);
    }
}
