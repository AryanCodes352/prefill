use tokio::sync::mpsc;

use crate::engine::AgentEngine;
use crate::engine::compact_llm;
use crate::engine::state::{AgentEvent, AgentState, RunSummary, UserCommand};
use crate::engine::turn::emit_state;
use crate::metrics::RunMetrics;
use crate::pricing::context_limit_for;
use crate::provider::Provider;
use crate::session::{SessionRecord, SessionStore};
use crate::tools::tool_definitions_for;
use crate::types::Message;

impl AgentEngine {
    pub fn with_system_prompt(mut self, system_prompt: String) -> Self {
        self.system_prompt = system_prompt;
        self
    }

    pub fn with_initial_messages(mut self, messages: Vec<Message>) -> Self {
        self.messages = messages;
        self
    }

    pub fn with_session(mut self, session: SessionStore) -> Self {
        self.session = Some(session);
        self
    }

    /// Long-lived command loop serving interactive frontends (e.g. Phase 2 TUI).
    pub async fn run_loop(
        &mut self,
        mut cmd_rx: mpsc::Receiver<UserCommand>,
        event_tx: mpsc::Sender<AgentEvent>,
    ) {
        loop {
            let next = match self.deferred_cmds.pop_front() {
                Some(cmd) => cmd,
                None => match cmd_rx.recv().await {
                    Some(cmd) => cmd,
                    None => break,
                },
            };
            match next {
                UserCommand::Prompt(text) | UserCommand::Steer(text) => {
                    let _ = self
                        .run_prompt_with_commands(&text, Some(&mut cmd_rx), &event_tx)
                        .await;
                }
                UserCommand::PromptWithBlocks(blocks) => {
                    let _ = self
                        .run_blocks_with_commands(blocks, Some(&mut cmd_rx), &event_tx)
                        .await;
                }
                UserCommand::Clear => {
                    self.messages.clear();
                    self.checkpoints.clear();
                }
                UserCommand::SetConfig(cfg) => match Provider::from_config(&cfg) {
                    Ok(p) => {
                        self.config.context_limit_tokens = context_limit_for(&cfg.model);
                        if !self.tools.is_read_only_mode() {
                            self.tools.set_subagent_provider(Some(p.clone()));
                        }
                        self.provider = Some(p);
                        self.refresh_tool_defs();
                    }
                    Err(err) => {
                        let _ = event_tx.send(AgentEvent::Error(err.to_string())).await;
                    }
                },
                UserCommand::SetWebSearch(web) => {
                    self.tools.set_web_search(web);
                    self.refresh_tool_defs();
                }
                UserCommand::SetReasoning(effort) => self.config.reasoning = effort,
                UserCommand::SetPermissionMode(mode) => self.config.permission_mode = mode,
                UserCommand::LoadSession { path, messages } => {
                    self.messages = messages;
                    self.checkpoints.clear();
                    match SessionStore::open(&path) {
                        Ok(store) => self.session = Some(store),
                        Err(err) => {
                            let _ = event_tx.send(AgentEvent::Error(err)).await;
                        }
                    }
                }
                UserCommand::Rewind(steps) => match self.checkpoints.rewind(steps) {
                    Ok(out) => {
                        self.messages.truncate(out.message_len);
                        let _ = event_tx
                            .send(AgentEvent::Rewound {
                                steps: out.steps,
                                files_restored: out.files_restored,
                                files_removed: out.files_removed,
                            })
                            .await;
                    }
                    Err(err) => {
                        let _ = event_tx.send(AgentEvent::Error(err)).await;
                    }
                },
                UserCommand::Compact => {
                    if let Some((before_tokens, after_tokens)) = compact_llm::compact_with_provider(
                        self.provider.as_ref(),
                        &mut self.messages,
                        1,
                    )
                    .await
                    {
                        let _ = event_tx
                            .send(AgentEvent::Compacted {
                                before_tokens,
                                after_tokens,
                            })
                            .await;
                    }
                }
                UserCommand::Approve { .. }
                | UserCommand::ApproveSession { .. }
                | UserCommand::Deny { .. }
                | UserCommand::Cancel => {}
            }
        }
    }

    fn refresh_tool_defs(&mut self) {
        self.tool_defs = tool_definitions_for(
            self.tools.has_web_search(),
            self.tools.has_subagent(),
            self.tools.is_read_only_mode(),
        );
    }

    pub(super) async fn push_message(
        &mut self,
        message: Message,
        event_tx: &mpsc::Sender<AgentEvent>,
    ) {
        if let Some(store) = &self.session
            && let Err(err) = store.append(&SessionRecord::Message {
                message: message.clone(),
            })
        {
            let _ = event_tx
                .send(AgentEvent::Error(format!("session log failed: {err}")))
                .await;
        }
        self.messages.push(message);
    }

    pub(super) async fn finish_run(
        &mut self,
        final_text: String,
        metrics: RunMetrics,
        event_tx: &mpsc::Sender<AgentEvent>,
    ) -> RunSummary {
        if let Some(store) = &self.session
            && let Err(err) = store.append(&SessionRecord::Metrics {
                metrics: metrics.clone(),
            })
        {
            let _ = event_tx
                .send(AgentEvent::Error(format!("session log failed: {err}")))
                .await;
        }
        emit_state(&mut self.state, AgentState::Idle, event_tx).await;
        let summary = RunSummary {
            final_text,
            metrics,
        };
        let _ = event_tx.send(AgentEvent::Done(summary.clone())).await;
        summary
    }
}
