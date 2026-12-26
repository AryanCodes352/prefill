use tokio::sync::mpsc;

use crate::engine::budget::{LoopAction, LoopDetector};
use crate::engine::diff_preview::rich_tool_preview;
use crate::engine::permissions::{
    self, ApprovalPolicy, PermissionMode, SessionAllowlist, evaluate_policy,
};
use crate::engine::rewind::CheckpointStore;
use crate::engine::state::{AgentEvent, AgentState, UserCommand};
use crate::engine::turn::{TurnControl, emit_state, wait_for_cancel};
use crate::tools::{ToolCall, ToolOutput, ToolRunner};

pub(super) struct ToolBatchOutcome {
    pub outputs: Vec<ToolOutput>,
    pub cancelled: bool,
    pub doom_aborted: bool,
}

pub(super) struct ToolExecCtx<'a> {
    pub tools: &'a ToolRunner,
    pub mode: PermissionMode,
    pub allowlist: &'a mut SessionAllowlist,
    pub checkpoints: &'a mut CheckpointStore,
    pub state: &'a mut AgentState,
    pub loop_detector: &'a mut LoopDetector,
}

pub(super) async fn resolve_and_run_tools(
    ctx: &mut ToolExecCtx<'_>,
    calls: &[ToolCall],
    ctrl: &mut TurnControl<'_, '_>,
    event_tx: &mpsc::Sender<AgentEvent>,
) -> ToolBatchOutcome {
    let mut slots: Vec<Option<(ToolOutput, bool)>> = vec![None; calls.len()];
    let mut approved_indices = Vec::new();
    let mut approved_calls = Vec::new();
    let mut cancelled = false;

    for (idx, call) in calls.iter().enumerate() {
        if cancelled {
            slots[idx] = Some((ToolOutput::err(&call.id, "cancelled by user"), false));
            continue;
        }
        let risk = permissions::classify_tool(call);
        match evaluate_policy(ctx.mode, call, risk, ctx.allowlist) {
            ApprovalPolicy::Allow => {
                ctx.checkpoints
                    .snapshot_for_call(ctx.tools.workspace(), call);
                approved_indices.push(idx);
                approved_calls.push(call.clone());
                continue;
            }
            ApprovalPolicy::DenyPlanMode => {
                slots[idx] = Some((
                    ToolOutput::err(
                        &call.id,
                        "blocked by plan (read-only) mode; switch mode to edit or run commands",
                    ),
                    false,
                ));
                continue;
            }
            ApprovalPolicy::Ask => {}
        }

        emit_state(ctx.state, AgentState::AwaitingApproval, event_tx).await;
        let preview = rich_tool_preview(call, ctx.tools.workspace())
            .unwrap_or_else(|| permissions::tool_preview(call));
        let _ = event_tx
            .send(AgentEvent::ApprovalRequired {
                id: call.id.clone(),
                name: call.name.clone(),
                risk,
                preview,
            })
            .await;

        match wait_for_approval(&call.id, ctrl).await {
            ApprovalDecision::Approve => {
                ctx.checkpoints
                    .snapshot_for_call(ctx.tools.workspace(), call);
                approved_indices.push(idx);
                approved_calls.push(call.clone());
            }
            ApprovalDecision::ApproveSession => {
                ctx.allowlist.allow_call(call);
                ctx.checkpoints
                    .snapshot_for_call(ctx.tools.workspace(), call);
                approved_indices.push(idx);
                approved_calls.push(call.clone());
            }
            ApprovalDecision::Deny(reason) => {
                slots[idx] = Some((ToolOutput::err(&call.id, reason), false));
            }
            ApprovalDecision::Cancel => {
                cancelled = true;
                slots[idx] = Some((ToolOutput::err(&call.id, "cancelled by user"), false));
            }
        }
    }

    if !approved_calls.is_empty() {
        emit_state(ctx.state, AgentState::RunningTools, event_tx).await;
        let (delta_tx, mut delta_rx) = mpsc::channel::<(String, String)>(32);
        let fwd_tx = event_tx.clone();
        let fwd_task = tokio::spawn(async move {
            while let Some((id, chunk)) = delta_rx.recv().await {
                if fwd_tx
                    .send(AgentEvent::ToolOutputDelta { id, chunk })
                    .await
                    .is_err()
                {
                    break;
                }
            }
        });
        let batch_result = tokio::select! {
            outputs = ctx.tools.execute_batch_streaming(&approved_calls, Some(delta_tx)) => Some(outputs),
            _ = wait_for_cancel(ctrl) => None,
        };
        let _ = fwd_task.await;
        match batch_result {
            Some(batch_outputs) => {
                for (orig_idx, out) in approved_indices.into_iter().zip(batch_outputs) {
                    slots[orig_idx] = Some((out, true));
                }
            }
            None => {
                cancelled = true;
                for (orig_idx, call) in approved_indices.into_iter().zip(&approved_calls) {
                    slots[orig_idx] = Some((ToolOutput::err(&call.id, "cancelled by user"), false));
                }
            }
        }
    }

    let mut outputs = Vec::with_capacity(calls.len());
    let mut doom_aborted = false;
    for (call, slot) in calls.iter().zip(slots) {
        let (mut out, executed) = slot.unwrap_or_else(|| {
            (
                ToolOutput::err(&call.id, "internal error: missing tool output"),
                false,
            )
        });
        if executed {
            if out.is_error {
                match ctx.loop_detector.record_error(call, &out.content) {
                    LoopAction::Continue => {}
                    LoopAction::Redirect => {
                        out.content.push_str(
                            "\n[ruy] Repeated identical failure detected. Try a different approach.",
                        );
                    }
                    LoopAction::Abort => {
                        out.content.push_str(
                            "\n[ruy] Aborting: repeated identical failure threshold reached.",
                        );
                        doom_aborted = true;
                    }
                }
            } else {
                ctx.loop_detector.record_success(&call.name);
            }
        }
        let _ = event_tx.send(AgentEvent::ToolFinished(out.clone())).await;
        outputs.push(out);
    }

    ToolBatchOutcome {
        outputs,
        cancelled,
        doom_aborted,
    }
}

enum ApprovalDecision {
    Approve,
    ApproveSession,
    Deny(String),
    Cancel,
}

async fn wait_for_approval(tool_use_id: &str, ctrl: &mut TurnControl<'_, '_>) -> ApprovalDecision {
    let Some(rx) = ctrl.cmd_rx.as_mut() else {
        return ApprovalDecision::Deny(
            "tool call denied: approval channel unavailable".to_string(),
        );
    };
    while let Some(cmd) = rx.recv().await {
        match cmd {
            UserCommand::Approve { tool_use_id: id } if id == tool_use_id => {
                return ApprovalDecision::Approve;
            }
            UserCommand::ApproveSession { tool_use_id: id } if id == tool_use_id => {
                return ApprovalDecision::ApproveSession;
            }
            UserCommand::Deny {
                tool_use_id: id,
                reason,
            } if id == tool_use_id => {
                let msg = match reason {
                    Some(r) if !r.trim().is_empty() => format!("tool call denied by user: {r}"),
                    _ => "tool call denied by user".to_string(),
                };
                return ApprovalDecision::Deny(msg);
            }
            UserCommand::Steer(msg) if !msg.trim().is_empty() => ctrl.pending_steers.push(msg),
            UserCommand::Cancel => return ApprovalDecision::Cancel,
            other => ctrl.deferred_cmds.push_back(other),
        }
    }
    ApprovalDecision::Deny("tool call denied: approval channel closed".to_string())
}
