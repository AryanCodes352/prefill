use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tokio::runtime::Runtime;

use crate::engine::permissions::PermissionMode;
use crate::engine::state::UserCommand;
use crate::error::RuyError;
use crate::session::default_data_dir;
use crate::tui::tabs::TabManager;
use crate::types::ReasoningEffort;

const STATE_VERSION: u32 = 1;

/// Persisted snapshot of one TUI tab for session/workspace restoration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersistedTab {
    pub title: String,
    pub custom_title: bool,
    pub session_path: Option<PathBuf>,
    pub permission_mode: String,
    pub reasoning: ReasoningEffort,
}

/// Persisted multi-tab workspace state saved under `~/.local/share/ruy/workspaces/`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersistedWorkspace {
    pub version: u32,
    pub workspace: String,
    pub active_tab: usize,
    pub tabs: Vec<PersistedTab>,
}

impl PersistedWorkspace {
    pub fn new(workspace: &Path, active_tab: usize, tabs: Vec<PersistedTab>) -> Self {
        Self {
            version: STATE_VERSION,
            workspace: workspace.display().to_string(),
            active_tab,
            tabs,
        }
    }
}

/// Computes the deterministic per-workspace state path inside `~/.local/share/ruy/workspaces/`.
pub fn workspace_state_path(workspace: &Path) -> Option<PathBuf> {
    let dir = default_data_dir()?.join("workspaces");
    let hash = fnv1a_64(workspace.to_string_lossy().as_bytes());
    Some(dir.join(format!("ws-{hash:016x}.json")))
}

/// Loads saved tab state for `workspace`, returning `None` if absent or unreadable.
pub fn load_workspace_state(workspace: &Path) -> Option<PersistedWorkspace> {
    let path = workspace_state_path(workspace)?;
    load_workspace_state_from(&path)
}

pub(crate) fn load_workspace_state_from(path: &Path) -> Option<PersistedWorkspace> {
    let raw = fs::read_to_string(path).ok()?;
    let state: PersistedWorkspace = serde_json::from_str(&raw).ok()?;
    if state.tabs.is_empty() {
        return None;
    }
    Some(state)
}

/// Atomically persists tab state for `workspace` so abrupt terminal closes never corrupt it.
pub fn save_workspace_state(workspace: &Path, state: &PersistedWorkspace) {
    let Some(path) = workspace_state_path(workspace) else {
        return;
    };
    let _ = save_workspace_state_to(&path, state);
}

pub(crate) fn save_workspace_state_to(
    path: &Path,
    state: &PersistedWorkspace,
) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| format!("failed to create workspace state dir: {err}"))?;
    }
    let json = serde_json::to_string_pretty(state)
        .map_err(|err| format!("failed to serialize workspace state: {err}"))?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, json).map_err(|err| format!("failed to write tmp state: {err}"))?;
    fs::rename(&tmp, path).map_err(|err| format!("failed to commit workspace state: {err}"))?;
    Ok(())
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

impl TabManager {
    /// Persists all open tabs, titles, modes, reasoning levels, and session paths for this workspace.
    pub fn save_state(&self) {
        if self.tabs.is_empty() {
            return;
        }
        let persisted: Vec<PersistedTab> = self
            .tabs
            .iter()
            .map(|t| PersistedTab {
                title: t.title.clone(),
                custom_title: t.custom_title,
                session_path: t.session_path.clone(),
                permission_mode: t.app.permission_mode.label().to_string(),
                reasoning: t.app.reasoning,
            })
            .collect();
        let ws = PersistedWorkspace::new(&self.spec.cwd, self.active, persisted);
        save_workspace_state(&self.spec.cwd, &ws);
    }

    /// Restores previously open tabs for this workspace, or spawns a fresh tab when none exist.
    pub fn restore_or_init(
        &mut self,
        runtime: &Runtime,
        resume_path: Option<PathBuf>,
        explicit_session: Option<PathBuf>,
    ) -> Result<(), RuyError> {
        if resume_path.is_some() || explicit_session.is_some() {
            return self.spawn_tab(runtime, resume_path, explicit_session);
        }
        let Some(saved) = load_workspace_state(&self.spec.cwd) else {
            return self.spawn_tab(runtime, None, None);
        };

        let mut restored = 0usize;
        for entry in saved.tabs {
            let valid_session = entry.session_path.filter(|p| p.is_file());
            if self.spawn_tab(runtime, valid_session, None).is_ok()
                && let Some(tab) = self.tabs.last_mut()
            {
                tab.title = entry.title;
                tab.custom_title = entry.custom_title;
                if let Ok(mode) = PermissionMode::parse(&entry.permission_mode) {
                    tab.app.permission_mode = mode;
                    let _ = tab.cmd_tx.try_send(UserCommand::SetPermissionMode(mode));
                }
                tab.app.reasoning = entry.reasoning;
                let _ = tab
                    .cmd_tx
                    .try_send(UserCommand::SetReasoning(entry.reasoning));
                restored += 1;
            }
        }
        if restored == 0 {
            return self.spawn_tab(runtime, None, None);
        }
        self.active = saved.active_tab.min(self.tabs.len() - 1);
        self.sync_tab_badges();
        if restored > 1 {
            self.active_tab_mut()
                .app
                .set_toast(format!("Restored {restored} tabs"));
        }
        self.save_state();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use tempfile::tempdir;

    use super::{
        PersistedTab, PersistedWorkspace, load_workspace_state_from, save_workspace_state_to,
    };
    use crate::types::ReasoningEffort;

    #[test]
    fn round_trips_persisted_workspace_tabs_atomically() {
        let dir = tempdir().unwrap();
        let state_file = dir.path().join("ws-test.json");
        let ws = PersistedWorkspace::new(
            Path::new("/repo/app"),
            1,
            vec![
                PersistedTab {
                    title: "frontend".into(),
                    custom_title: true,
                    session_path: Some(dir.path().join("s1.jsonl")),
                    permission_mode: "build".into(),
                    reasoning: ReasoningEffort::Medium,
                },
                PersistedTab {
                    title: "backend".into(),
                    custom_title: true,
                    session_path: Some(dir.path().join("s2.jsonl")),
                    permission_mode: "plan".into(),
                    reasoning: ReasoningEffort::High,
                },
            ],
        );

        save_workspace_state_to(&state_file, &ws).unwrap();
        let loaded = load_workspace_state_from(&state_file).unwrap();
        assert_eq!(loaded, ws);
    }
}
