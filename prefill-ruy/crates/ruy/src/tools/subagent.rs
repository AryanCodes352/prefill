use std::future::Future;
use std::pin::Pin;

use tokio::sync::mpsc;

use crate::engine::AgentEngine;
use crate::engine::permissions::PermissionMode;
use crate::engine::state::{AgentEvent, EngineConfig};
use crate::provider::Provider;
use crate::tools::ToolRunner;
use crate::tools::sandbox::WorkspaceRoot;
use crate::types::ReasoningEffort;

const SUBAGENT_DEFAULT_MAX_TURNS: u32 = 10;
const SUBAGENT_MAX_TURNS_CAP: u32 = 20;

/// Runs an isolated read-only subagent with a fresh context window to answer a focused query.
pub fn run_subagent(
    provider: Provider,
    ws: WorkspaceRoot,
    task: String,
    max_turns: Option<u32>,
) -> Pin<Box<dyn Future<Output = Result<String, String>> + Send>> {
    Box::pin(async move {
        if task.trim().is_empty() {
            return Err("subagent task cannot be empty".to_string());
        }
        let turns = max_turns
            .unwrap_or(SUBAGENT_DEFAULT_MAX_TURNS)
            .clamp(1, SUBAGENT_MAX_TURNS_CAP);
        let root = ws.root().to_path_buf();
        let tools = ToolRunner::new(ws).read_only_mode();
        let config = EngineConfig {
            max_turns: turns,
            reasoning: ReasoningEffort::Low,
            permission_mode: PermissionMode::Plan,
            ..EngineConfig::default()
        };
        let mut engine = AgentEngine::new(provider, tools, &root, config);
        let (tx, mut rx) = mpsc::channel::<AgentEvent>(64);

        let drain = tokio::spawn(async move { while rx.recv().await.is_some() {} });

        let prompt = format!(
            "You are a read-only research subagent. Inspect the workspace and return a concise, factual answer (with file paths and line numbers) for this task:\n\n{task}"
        );
        let result = engine.run_prompt_with_commands(&prompt, None, &tx).await;
        drop(tx);
        let _ = drain.await;

        match result {
            Ok(summary) => {
                let text = summary.final_text.trim();
                if text.is_empty() {
                    Ok(format!(
                        "(subagent finished in {} turns with no text output)",
                        summary.metrics.turns
                    ))
                } else {
                    Ok(text.to_string())
                }
            }
            Err(err) => Err(format!("subagent failed: {err}")),
        }
    })
}
