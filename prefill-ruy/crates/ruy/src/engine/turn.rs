use std::collections::VecDeque;
use std::time::Instant;

use tokio::sync::mpsc;

use crate::engine::state::{AgentEvent, AgentState, UserCommand};
use crate::error::RuyError;
use crate::provider::{ChatRequest, ChatResponse, Provider, StopReason, StreamEvent};
use crate::tools::ToolCall;
use crate::types::{ContentBlock, Message};

pub(super) struct TurnControl<'a, 'b> {
    pub cmd_rx: &'a mut Option<&'b mut mpsc::Receiver<UserCommand>>,
    pub pending_steers: &'a mut Vec<String>,
    pub deferred_cmds: &'a mut VecDeque<UserCommand>,
}

pub(super) enum StreamTurnOutcome {
    Finished {
        response: ChatResponse,
        ttft_ms: Option<u64>,
    },
    Cancelled,
}

pub(super) async fn emit_state(
    state: &mut AgentState,
    next: AgentState,
    event_tx: &mpsc::Sender<AgentEvent>,
) {
    if *state != next {
        *state = next;
        let _ = event_tx.send(AgentEvent::StateChanged(next)).await;
    }
}

pub(super) async fn stream_turn(
    provider: &Provider,
    req: ChatRequest,
    ctrl: &mut TurnControl<'_, '_>,
    event_tx: &mpsc::Sender<AgentEvent>,
) -> Result<StreamTurnOutcome, RuyError> {
    let (stream_tx, mut stream_rx) = mpsc::channel::<StreamEvent>(64);
    let provider = provider.clone();
    let handle = tokio::spawn(async move { provider.stream_chat(&req, &stream_tx).await });

    let start = Instant::now();
    let mut ttft_ms: Option<u64> = None;

    loop {
        tokio::select! {
            maybe_ev = stream_rx.recv() => {
                match maybe_ev {
                    Some(ev) => {
                        record_and_forward_event(ev, start, &mut ttft_ms, event_tx).await;
                    }
                    None => break,
                }
            }
            maybe_cmd = recv_command(ctrl.cmd_rx) => {
                match maybe_cmd {
                    Some(UserCommand::Cancel) => {
                        handle.abort();
                        return Ok(StreamTurnOutcome::Cancelled);
                    }
                    Some(UserCommand::Steer(msg)) if !msg.trim().is_empty() => {
                        ctrl.pending_steers.push(msg);
                    }
                    Some(other) => ctrl.deferred_cmds.push_back(other),
                    None => {}
                }
            }
        }
    }

    let response = handle
        .await
        .map_err(|err| RuyError::Provider(format!("stream task failed: {err}")))??;
    Ok(StreamTurnOutcome::Finished { response, ttft_ms })
}

async fn record_and_forward_event(
    ev: StreamEvent,
    start: Instant,
    ttft_ms: &mut Option<u64>,
    event_tx: &mpsc::Sender<AgentEvent>,
) {
    let agent_ev = match ev {
        StreamEvent::TextDelta(text) => {
            ttft_ms.get_or_insert_with(|| start.elapsed().as_millis() as u64);
            AgentEvent::TextDelta(text)
        }
        StreamEvent::ThinkingDelta(thinking) => {
            ttft_ms.get_or_insert_with(|| start.elapsed().as_millis() as u64);
            AgentEvent::ThinkingDelta(thinking)
        }
        StreamEvent::ToolCallStart { id, name } => {
            ttft_ms.get_or_insert_with(|| start.elapsed().as_millis() as u64);
            AgentEvent::ToolStart { id, name }
        }
        StreamEvent::Usage(_) => return,
    };
    let _ = event_tx.send(agent_ev).await;
}

async fn recv_command(
    cmd_rx: &mut Option<&mut mpsc::Receiver<UserCommand>>,
) -> Option<UserCommand> {
    match cmd_rx.as_mut() {
        Some(rx) => rx.recv().await,
        None => std::future::pending().await,
    }
}

pub(super) async fn wait_for_cancel(ctrl: &mut TurnControl<'_, '_>) {
    let Some(rx) = ctrl.cmd_rx.as_mut() else {
        std::future::pending::<()>().await;
        return;
    };
    while let Some(cmd) = rx.recv().await {
        match cmd {
            UserCommand::Cancel => return,
            UserCommand::Steer(msg) if !msg.trim().is_empty() => ctrl.pending_steers.push(msg),
            other => ctrl.deferred_cmds.push_back(other),
        }
    }
    std::future::pending::<()>().await;
}

pub(super) fn drain_steers(ctrl: &mut TurnControl<'_, '_>) {
    let Some(rx) = ctrl.cmd_rx.as_mut() else {
        return;
    };
    while let Ok(cmd) = rx.try_recv() {
        match cmd {
            UserCommand::Steer(msg) if !msg.trim().is_empty() => ctrl.pending_steers.push(msg),
            other => ctrl.deferred_cmds.push_back(other),
        }
    }
}

pub(super) async fn consume_steers(
    pending: &mut Vec<String>,
    event_tx: &mpsc::Sender<AgentEvent>,
) -> Vec<ContentBlock> {
    let mut blocks = Vec::with_capacity(pending.len());
    for steer in pending.drain(..) {
        let _ = event_tx.send(AgentEvent::SteerApplied(steer.clone())).await;
        blocks.push(ContentBlock::Text {
            text: format!("[User steering]: {steer}"),
        });
    }
    blocks
}

pub(super) fn extract_tool_calls(message: &Message) -> Vec<ToolCall> {
    message
        .content
        .iter()
        .filter_map(|block| match block {
            ContentBlock::ToolUse { id, name, input } => Some(ToolCall {
                id: id.clone(),
                name: name.clone(),
                input: input.clone(),
            }),
            _ => None,
        })
        .collect()
}

pub(super) fn extract_text(message: &Message) -> String {
    message
        .content
        .iter()
        .filter_map(|block| match block {
            ContentBlock::Text { text } => Some(text.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("")
}

pub(super) fn stop_reason_label(reason: StopReason) -> &'static str {
    match reason {
        StopReason::EndTurn => "end_turn",
        StopReason::ToolUse => "tool_use",
        StopReason::MaxTokens => "max_tokens",
        StopReason::Other => "other",
    }
}
