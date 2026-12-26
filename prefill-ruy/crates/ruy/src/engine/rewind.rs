use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

use crate::tools::ToolCall;
use crate::tools::sandbox::WorkspaceRoot;

const MAX_CHECKPOINTS: usize = 50;

/// Snapshot of one user turn: message count before the turn + pre-mutation file states.
#[derive(Debug, Clone)]
pub struct Checkpoint {
    pub label: String,
    pub message_len: usize,
    /// Map of canonical path -> `Some(previous_bytes)` or `None` if file did not exist.
    pub files: HashMap<PathBuf, Option<Vec<u8>>>,
}

/// Summary returned after restoring one or more checkpoints.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RewindOutcome {
    pub steps: usize,
    pub message_len: usize,
    pub files_restored: usize,
    pub files_removed: usize,
    pub label: String,
}

/// Tracks per-turn file and conversation checkpoints for `/rewind`.
#[derive(Debug, Default, Clone)]
pub struct CheckpointStore {
    checkpoints: Vec<Checkpoint>,
}

impl CheckpointStore {
    pub fn begin_turn(&mut self, label: impl Into<String>, message_len: usize) {
        if self.checkpoints.len() >= MAX_CHECKPOINTS {
            self.checkpoints.remove(0);
        }
        self.checkpoints.push(Checkpoint {
            label: label.into(),
            message_len,
            files: HashMap::new(),
        });
    }

    /// Snapshots target file before `edit_file` / `write_file` mutates it.
    pub fn snapshot_for_call(&mut self, ws: &WorkspaceRoot, call: &ToolCall) {
        if !matches!(call.name.as_str(), "edit_file" | "write_file") {
            return;
        }
        let Some(rel) = call.input.get("path").and_then(serde_json::Value::as_str) else {
            return;
        };
        let Some(cp) = self.checkpoints.last_mut() else {
            return;
        };
        let path = match ws.resolve_existing(rel) {
            Ok(p) => p,
            Err(_) => match ws.resolve_for_write(rel) {
                Ok(p) => p,
                Err(_) => return,
            },
        };
        if cp.files.contains_key(&path) {
            return;
        }
        let prev = if path.is_file() {
            fs::read(&path).ok()
        } else {
            None
        };
        cp.files.insert(path, prev);
    }

    pub fn clear(&mut self) {
        self.checkpoints.clear();
    }

    /// Rewinds the last `steps` turns (default 1), restoring files on disk in reverse order.
    pub fn rewind(&mut self, steps: usize) -> Result<RewindOutcome, String> {
        let count = steps.max(1);
        if self.checkpoints.is_empty() {
            return Err("nothing to rewind (no checkpoints yet)".to_string());
        }
        let actual = count.min(self.checkpoints.len());
        let mut files_restored = 0usize;
        let mut files_removed = 0usize;
        let mut target_msg_len = 0usize;
        let mut label = String::new();

        for _ in 0..actual {
            if let Some(cp) = self.checkpoints.pop() {
                target_msg_len = cp.message_len;
                label = cp.label;
                for (path, prev) in cp.files {
                    match prev {
                        Some(bytes) => {
                            if let Some(parent) = path.parent() {
                                let _ = fs::create_dir_all(parent);
                            }
                            fs::write(&path, bytes).map_err(|err| {
                                format!("failed to restore '{}': {err}", path.display())
                            })?;
                            files_restored += 1;
                        }
                        None => {
                            if path.exists() {
                                fs::remove_file(&path).map_err(|err| {
                                    format!("failed to remove '{}': {err}", path.display())
                                })?;
                                files_removed += 1;
                            }
                        }
                    }
                }
            }
        }

        Ok(RewindOutcome {
            steps: actual,
            message_len: target_msg_len,
            files_restored,
            files_removed,
            label,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use serde_json::json;
    use tempfile::tempdir;

    use super::CheckpointStore;
    use crate::tools::ToolCall;
    use crate::tools::sandbox::WorkspaceRoot;

    #[test]
    fn rewind_restores_modified_and_deletes_created_files() {
        let dir = tempdir().unwrap();
        let ws = WorkspaceRoot::new(dir.path()).unwrap();
        let existing = dir.path().join("a.txt");
        let created = dir.path().join("new.txt");
        fs::write(&existing, "before").unwrap();

        let mut store = CheckpointStore::default();
        store.begin_turn("turn 1", 0);
        store.snapshot_for_call(
            &ws,
            &ToolCall {
                id: "1".into(),
                name: "edit_file".into(),
                input: json!({ "path": "a.txt" }),
            },
        );
        store.snapshot_for_call(
            &ws,
            &ToolCall {
                id: "2".into(),
                name: "write_file".into(),
                input: json!({ "path": "new.txt" }),
            },
        );

        fs::write(&existing, "after").unwrap();
        fs::write(&created, "brand new").unwrap();

        let outcome = store.rewind(1).unwrap();
        assert_eq!(outcome.steps, 1);
        assert_eq!(outcome.message_len, 0);
        assert_eq!(outcome.files_restored, 1);
        assert_eq!(outcome.files_removed, 1);
        assert_eq!(fs::read_to_string(&existing).unwrap(), "before");
        assert!(!created.exists());
    }
}
