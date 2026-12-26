use std::fs;

use crate::tools::ToolCall;
use crate::tools::sandbox::WorkspaceRoot;

const MAX_DIFF_LINES: usize = 14;

/// Builds a compact colorizable diff preview for `edit_file` / `write_file` approvals.
/// Falls back to a single-line summary for other tools.
pub fn rich_tool_preview(call: &ToolCall, ws: &WorkspaceRoot) -> Option<String> {
    match call.name.as_str() {
        "edit_file" => {
            let path = call.input.get("path")?.as_str()?;
            let old_str = call.input.get("old_str")?.as_str()?;
            let new_str = call.input.get("new_str")?.as_str()?;
            Some(format_edit_diff(path, old_str, new_str))
        }
        "write_file" => {
            let path = call.input.get("path")?.as_str()?;
            let content = call.input.get("content")?.as_str()?;
            let existing = ws
                .resolve_existing(path)
                .ok()
                .and_then(|p| fs::read_to_string(p).ok());
            Some(format_write_diff(path, existing.as_deref(), content))
        }
        _ => None,
    }
}

fn format_edit_diff(path: &str, old_str: &str, new_str: &str) -> String {
    let mut lines = vec![format!("--- {path}"), format!("+++ {path}")];
    for (idx, l) in old_str.lines().enumerate() {
        if idx >= MAX_DIFF_LINES / 2 {
            lines.push("…".to_string());
            break;
        }
        lines.push(format!("-{l}"));
    }
    for (idx, l) in new_str.lines().enumerate() {
        if idx >= MAX_DIFF_LINES / 2 {
            lines.push("…".to_string());
            break;
        }
        lines.push(format!("+{l}"));
    }
    lines.join("\n")
}

fn format_write_diff(path: &str, existing: Option<&str>, new_content: &str) -> String {
    let total = new_content.lines().count();
    let header = match existing {
        Some(old) => format!(
            "overwrite {path} ({} -> {} lines)",
            old.lines().count(),
            total
        ),
        None => format!("create {path} ({total} lines)"),
    };
    let mut lines = vec![header];
    for l in new_content.lines().take(MAX_DIFF_LINES - 2) {
        lines.push(format!("+{l}"));
    }
    if total > MAX_DIFF_LINES - 2 {
        lines.push(format!("… (+{} more lines)", total - (MAX_DIFF_LINES - 2)));
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use tempfile::tempdir;

    use super::rich_tool_preview;
    use crate::tools::ToolCall;
    use crate::tools::sandbox::WorkspaceRoot;

    #[test]
    fn formats_unified_diff_for_edit_and_write() {
        let dir = tempdir().unwrap();
        let ws = WorkspaceRoot::new(dir.path()).unwrap();

        let edit = ToolCall {
            id: "1".into(),
            name: "edit_file".into(),
            input: json!({ "path": "a.rs", "old_str": "let x = 1;", "new_str": "let x = 2;" }),
        };
        let preview = rich_tool_preview(&edit, &ws).unwrap();
        assert!(preview.contains("-let x = 1;"));
        assert!(preview.contains("+let x = 2;"));

        let write = ToolCall {
            id: "2".into(),
            name: "write_file".into(),
            input: json!({ "path": "b.rs", "content": "fn hi() {}\n" }),
        };
        let wprev = rich_tool_preview(&write, &ws).unwrap();
        assert!(wprev.contains("create b.rs"));
        assert!(wprev.contains("+fn hi() {}"));
    }
}
