use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::metrics::RunMetrics;
use crate::types::Message;

const MAX_HISTORY_ENTRIES: usize = 200;

/// One record written per line in an append-only JSONL session log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SessionRecord {
    Header {
        version: u32,
        model: String,
        workspace: String,
    },
    Message {
        message: Message,
    },
    Metrics {
        metrics: RunMetrics,
    },
}

/// Summary metadata for a saved session listed by `/sessions`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionSummary {
    pub id: String,
    pub path: PathBuf,
    pub model: String,
    pub workspace: String,
    pub message_count: usize,
}

/// Append-only JSONL persistence for conversation history and run metrics.
#[derive(Debug, Clone)]
pub struct SessionStore {
    path: PathBuf,
}

impl SessionStore {
    /// Opens or creates a session log, creating parent directories if needed.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, String> {
        let path = path.as_ref().to_path_buf();
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent).map_err(|err| {
                format!(
                    "failed to create session directory {}: {err}",
                    parent.display()
                )
            })?;
        }
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .map_err(|err| format!("failed to open session file {}: {err}", path.display()))?;
        Ok(Self { path })
    }

    /// Appends one serialized `SessionRecord` line and flushes immediately.
    pub fn append(&self, record: &SessionRecord) -> Result<(), String> {
        let mut line = serde_json::to_string(record)
            .map_err(|err| format!("failed to serialize session record: {err}"))?;
        line.push('\n');

        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .map_err(|err| format!("failed to open session file {}: {err}", self.path.display()))?;
        file.write_all(line.as_bytes()).map_err(|err| {
            format!(
                "failed to write session file {}: {err}",
                self.path.display()
            )
        })?;
        file.flush().map_err(|err| {
            format!(
                "failed to flush session file {}: {err}",
                self.path.display()
            )
        })?;
        Ok(())
    }

    /// Reads and parses all non-empty JSONL records from `path`.
    pub fn load(path: impl AsRef<Path>) -> Result<Vec<SessionRecord>, String> {
        let path = path.as_ref();
        let contents = fs::read_to_string(path)
            .map_err(|err| format!("failed to read session file {}: {err}", path.display()))?;

        let mut records = Vec::new();
        for (idx, line) in contents.lines().enumerate() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let record: SessionRecord = serde_json::from_str(trimmed).map_err(|err| {
                format!(
                    "invalid session record at {} line {}: {err}",
                    path.display(),
                    idx + 1
                )
            })?;
            records.push(record);
        }
        Ok(records)
    }

    /// Extracts all conversation messages from a saved session file.
    pub fn load_messages(path: impl AsRef<Path>) -> Result<Vec<Message>, String> {
        let records = Self::load(path)?;
        Ok(records
            .into_iter()
            .filter_map(|r| match r {
                SessionRecord::Message { message } => Some(message),
                _ => None,
            })
            .collect())
    }
}

pub fn default_data_dir() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share/ruy"))
}

pub fn default_sessions_dir() -> Option<PathBuf> {
    default_data_dir().map(|d| d.join("sessions"))
}

pub fn new_auto_session_path() -> Option<PathBuf> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(1);

    let dir = default_sessions_dir()?;
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let pid = std::process::id();
    let seq = SEQ.fetch_add(1, Ordering::Relaxed);
    Some(dir.join(format!("s-{secs}-{pid}-{seq}.jsonl")))
}

/// Lists saved sessions in `dir`, newest first.
pub fn list_sessions_in(dir: &Path) -> Vec<SessionSummary> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("jsonl"))
        .collect();
    files.sort_by(|a, b| b.file_name().cmp(&a.file_name()));

    files
        .into_iter()
        .take(25)
        .filter_map(|path| summarize_session(&path))
        .collect()
}

pub fn list_sessions() -> Vec<SessionSummary> {
    default_sessions_dir()
        .map(|d| list_sessions_in(&d))
        .unwrap_or_default()
}

pub fn latest_session_path() -> Option<PathBuf> {
    let sessions = list_sessions();
    sessions
        .iter()
        .find(|s| s.message_count > 0)
        .or_else(|| sessions.first())
        .map(|s| s.path.clone())
}

pub fn resolve_resume_path(id_or_path: &str) -> Result<PathBuf, String> {
    let direct = PathBuf::from(id_or_path);
    if direct.is_file() {
        return Ok(direct);
    }
    if let Some(dir) = default_sessions_dir() {
        let with_ext = dir.join(format!("{id_or_path}.jsonl"));
        if with_ext.is_file() {
            return Ok(with_ext);
        }
        let exact = dir.join(id_or_path);
        if exact.is_file() {
            return Ok(exact);
        }
        for s in list_sessions_in(&dir) {
            if s.id.starts_with(id_or_path) {
                return Ok(s.path);
            }
        }
    }
    Err(format!("saved session '{id_or_path}' not found"))
}

fn summarize_session(path: &Path) -> Option<SessionSummary> {
    let records = SessionStore::load(path).ok()?;
    let id = path.file_stem()?.to_str()?.to_string();
    let mut model = String::new();
    let mut workspace = String::new();
    let mut message_count = 0usize;
    for r in records {
        match r {
            SessionRecord::Header {
                model: m,
                workspace: w,
                ..
            } => {
                model = m;
                workspace = w;
            }
            SessionRecord::Message { .. } => message_count += 1,
            SessionRecord::Metrics { .. } => {}
        }
    }
    Some(SessionSummary {
        id,
        path: path.to_path_buf(),
        model,
        workspace,
        message_count,
    })
}

/// Loads persisted TUI prompt history from `~/.local/share/ruy/history.txt`.
pub fn load_prompt_history() -> Vec<String> {
    let Some(path) = default_data_dir().map(|d| d.join("history.txt")) else {
        return Vec::new();
    };
    let Ok(raw) = fs::read_to_string(path) else {
        return Vec::new();
    };
    raw.lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.replace("\\n", "\n"))
        .collect()
}

/// Appends one prompt entry to `~/.local/share/ruy/history.txt`, keeping the newest entries.
pub fn append_prompt_history(entry: &str) {
    let Some(dir) = default_data_dir() else {
        return;
    };
    if fs::create_dir_all(&dir).is_err() {
        return;
    }
    let path = dir.join("history.txt");
    let mut lines: Vec<String> = fs::read_to_string(&path)
        .unwrap_or_default()
        .lines()
        .map(str::to_string)
        .collect();
    let encoded = entry.replace('\n', "\\n");
    if lines.last().is_some_and(|l| l == &encoded) {
        return;
    }
    lines.push(encoded);
    if lines.len() > MAX_HISTORY_ENTRIES {
        let drop_n = lines.len() - MAX_HISTORY_ENTRIES;
        lines.drain(..drop_n);
    }
    let _ = fs::write(path, format!("{}\n", lines.join("\n")));
}

#[cfg(test)]
mod tests {
    use tempfile::tempdir;

    use super::{SessionRecord, SessionStore, list_sessions_in};
    use crate::metrics::RunMetrics;
    use crate::types::{ContentBlock, Message, Role, TokenUsage};

    #[test]
    fn session_store_appends_reloads_and_lists_sessions() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("s-100-1.jsonl");
        let store = SessionStore::open(&path).unwrap();

        let header = SessionRecord::Header {
            version: 2,
            model: "claude-sonnet-4-6".to_string(),
            workspace: "/repo".to_string(),
        };
        let msg = SessionRecord::Message {
            message: Message {
                role: Role::Assistant,
                content: vec![ContentBlock::Text {
                    text: "Done.".to_string(),
                }],
            },
        };
        let metrics = SessionRecord::Metrics {
            metrics: RunMetrics {
                turns: 1,
                total_usage: TokenUsage {
                    input: 100,
                    output: 20,
                    cache_read: 50,
                    cache_write: 0,
                },
                tool_calls: 1,
                tool_errors: 0,
                ttft_ms: Some(90),
                duration_ms: 250,
                compactions: 0,
                stop_reason: "end_turn".to_string(),
            },
        };

        store.append(&header).unwrap();
        store.append(&msg).unwrap();
        store.append(&metrics).unwrap();

        let loaded = SessionStore::load(&path).unwrap();
        assert_eq!(loaded, vec![header, msg, metrics]);
        assert_eq!(SessionStore::load_messages(&path).unwrap().len(), 1);
        let listed = list_sessions_in(dir.path());
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].id, "s-100-1");
        assert_eq!(listed[0].message_count, 1);
    }
}
