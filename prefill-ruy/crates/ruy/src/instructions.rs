use std::fs;
use std::path::{Path, PathBuf};

/// Maximum bytes loaded from project/global instruction files to protect context budget.
const MAX_INSTRUCTIONS_BYTES: usize = 16 * 1024;

/// Discovered project and global instruction text (`AGENTS.md` / `CLAUDE.md`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LoadedInstructions {
    pub sources: Vec<PathBuf>,
    pub content: String,
}

/// Discovers `AGENTS.md` / `CLAUDE.md` in `workspace_root` and `~/.config/ruy/AGENTS.md`.
pub fn load_project_instructions(workspace_root: &Path) -> LoadedInstructions {
    let mut candidates = Vec::new();
    if let Some(home) = std::env::var_os("HOME") {
        candidates.push(PathBuf::from(home).join(".config/ruy/AGENTS.md"));
    }
    let repo_agents = workspace_root.join("AGENTS.md");
    if repo_agents.is_file() {
        candidates.push(repo_agents);
    } else {
        let repo_claude = workspace_root.join("CLAUDE.md");
        if repo_claude.is_file() {
            candidates.push(repo_claude);
        }
    }
    load_from_paths(&candidates, MAX_INSTRUCTIONS_BYTES)
}

pub(crate) fn load_from_paths(paths: &[PathBuf], max_bytes: usize) -> LoadedInstructions {
    let mut sources = Vec::new();
    let mut out = String::new();

    for path in paths {
        let Ok(raw) = fs::read_to_string(path) else {
            continue;
        };
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let header = format!(
            "\n\n# Instructions ({})\n",
            path.file_name().and_then(|n| n.to_str()).unwrap_or("file")
        );
        let remaining = max_bytes.saturating_sub(out.len());
        if remaining <= header.len() + 32 {
            break;
        }
        out.push_str(&header);
        let budget = remaining - header.len();
        if trimmed.len() <= budget {
            out.push_str(trimmed);
        } else {
            let cut = floor_char_boundary(trimmed, budget.saturating_sub(24));
            out.push_str(&trimmed[..cut]);
            out.push_str("\n…[truncated]");
        }
        sources.push(path.clone());
    }

    LoadedInstructions {
        sources,
        content: out,
    }
}

fn floor_char_boundary(s: &str, max_bytes: usize) -> usize {
    if max_bytes >= s.len() {
        return s.len();
    }
    let mut idx = max_bytes;
    while idx > 0 && !s.is_char_boundary(idx) {
        idx -= 1;
    }
    idx
}

#[cfg(test)]
mod tests {
    use std::fs;
    use tempfile::tempdir;

    use super::{load_from_paths, load_project_instructions};

    #[test]
    fn prefers_agents_md_over_claude_md() {
        let dir = tempdir().unwrap();
        fs::write(dir.path().join("AGENTS.md"), "Use cargo test.").unwrap();
        fs::write(dir.path().join("CLAUDE.md"), "Ignored fallback.").unwrap();

        let loaded = load_project_instructions(dir.path());
        assert!(loaded.content.contains("Use cargo test."));
        assert!(!loaded.content.contains("Ignored fallback."));
    }

    #[test]
    fn falls_back_to_claude_md_and_truncates_oversized_files() {
        let dir = tempdir().unwrap();
        let claude = dir.path().join("CLAUDE.md");
        fs::write(&claude, "x".repeat(500)).unwrap();

        let loaded = load_from_paths(&[claude], 160);
        assert_eq!(loaded.sources.len(), 1);
        assert!(loaded.content.contains("…[truncated]"));
    }
}
