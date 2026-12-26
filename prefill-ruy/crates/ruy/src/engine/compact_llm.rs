use tokio::sync::mpsc;

use crate::engine::compaction::{
    KEEP_RECENT_MESSAGES, compact_if_needed, estimate_tokens, find_safe_split,
    prune_stale_tool_outputs,
};
use crate::provider::{ChatRequest, Provider, StreamEvent};
use crate::types::{ContentBlock, Message, ReasoningEffort, Role};

const MAX_TRANSCRIPT_CHARS: usize = 32_000;

/// Runs two-stage compaction, using `provider` to summarize folded middle turns when possible.
/// Falls back cleanly to deterministic compaction if the LLM summary call fails.
pub async fn compact_with_provider(
    provider: Option<&Provider>,
    messages: &mut Vec<Message>,
    context_limit: usize,
) -> Option<(usize, usize)> {
    let threshold = context_limit.saturating_mul(80) / 100;
    let before = estimate_tokens(messages);
    if before <= threshold {
        return None;
    }

    prune_stale_tool_outputs(messages);
    let after_stage1 = estimate_tokens(messages);
    if after_stage1 <= threshold {
        return (after_stage1 < before).then_some((before, after_stage1));
    }

    if messages.len() <= KEEP_RECENT_MESSAGES + 2 {
        return (after_stage1 < before).then_some((before, after_stage1));
    }

    let target = messages.len().saturating_sub(KEEP_RECENT_MESSAGES);
    let Some(split) = find_safe_split(messages, target) else {
        return (after_stage1 < before).then_some((before, after_stage1));
    };

    if let Some(p) = provider
        && let Some(summary) = summarize_middle(p, &messages[1..split]).await
    {
        apply_folded_summary(messages, split, summary);
        let after = estimate_tokens(messages);
        return (after < before).then_some((before, after));
    }

    compact_if_needed(messages, context_limit)
}

async fn summarize_middle(provider: &Provider, middle: &[Message]) -> Option<String> {
    let transcript = render_transcript(middle);
    if transcript.is_empty() {
        return None;
    }
    let req = ChatRequest {
        system: "Summarize the earlier coding session concisely for continuation. Include:\n\
                 1. Goal & decisions made\n\
                 2. Files read/modified (with exact paths)\n\
                 3. Key findings, errors, and remaining work.\n\
                 Keep it factual and under 300 words."
            .to_string(),
        messages: vec![Message::user_text(transcript)],
        tools: Vec::new(),
        reasoning: ReasoningEffort::Off,
        max_tokens: 1024,
    };
    let (tx, mut rx) = mpsc::channel::<StreamEvent>(32);
    let drain = tokio::spawn(async move { while rx.recv().await.is_some() {} });
    let resp = provider.stream_chat(&req, &tx).await.ok();
    drop(tx);
    let _ = drain.await;

    let text: String = resp?
        .message
        .content
        .into_iter()
        .filter_map(|b| match b {
            ContentBlock::Text { text } => Some(text),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("");
    let trimmed = text.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(format!(
            "[Compacted session summary of {} earlier messages]\n{trimmed}",
            middle.len()
        ))
    }
}

fn render_transcript(messages: &[Message]) -> String {
    let mut out = String::new();
    for msg in messages {
        let role = match msg.role {
            Role::User => "USER",
            Role::Assistant => "ASSISTANT",
        };
        for block in &msg.content {
            let piece = match block {
                ContentBlock::Text { text } => format!("{role}: {text}\n"),
                ContentBlock::ToolUse { name, input, .. } => {
                    format!("{role} TOOL_CALL {name}: {input}\n")
                }
                ContentBlock::ToolResult {
                    content, is_error, ..
                } => {
                    let tag = if *is_error { "TOOL_ERR" } else { "TOOL_OUT" };
                    let snippet: String = content.chars().take(400).collect();
                    format!("{tag}: {snippet}\n")
                }
                ContentBlock::Thinking { .. } | ContentBlock::Image { .. } => continue,
            };
            if out.len() + piece.len() > MAX_TRANSCRIPT_CHARS {
                out.push_str("…[transcript truncated]\n");
                return out;
            }
            out.push_str(&piece);
        }
    }
    out
}

fn apply_folded_summary(messages: &mut Vec<Message>, split: usize, summary: String) {
    let first = messages[0].clone();
    let tail: Vec<Message> = messages.drain(split..).collect();
    let first_role = first.role;
    let tail_role = tail[0].role;

    let mut compacted = Vec::with_capacity(tail.len() + 3);
    compacted.push(first);
    match (first_role, tail_role) {
        (Role::User, Role::User) => compacted.push(text_msg(Role::Assistant, summary)),
        (Role::Assistant, Role::Assistant) => compacted.push(text_msg(Role::User, summary)),
        (Role::User, Role::Assistant) => {
            compacted.push(text_msg(Role::Assistant, summary));
            compacted.push(text_msg(
                Role::User,
                "Continue from the compacted summary.".to_string(),
            ));
        }
        (Role::Assistant, Role::User) => {
            compacted.push(text_msg(Role::User, summary));
            compacted.push(text_msg(
                Role::Assistant,
                "Acknowledged compacted summary.".to_string(),
            ));
        }
    }
    compacted.extend(tail);
    *messages = compacted;
}

fn text_msg(role: Role, text: String) -> Message {
    Message {
        role,
        content: vec![ContentBlock::Text { text }],
    }
}

#[cfg(test)]
mod tests {
    use super::compact_with_provider;
    use crate::provider::mock::MockProvider;
    use crate::provider::{ChatResponse, Provider, StopReason};
    use crate::types::{ContentBlock, Message, Role, TokenUsage};

    #[tokio::test]
    async fn llm_compaction_inserts_model_summary_and_reduces_tokens() {
        let resp = ChatResponse {
            message: Message {
                role: Role::Assistant,
                content: vec![ContentBlock::Text {
                    text: "Goal: fix parser. Edited src/lib.rs.".to_string(),
                }],
            },
            usage: TokenUsage::default(),
            stop_reason: StopReason::EndTurn,
        };
        let mock = Provider::Mock(MockProvider::new(vec![Ok((vec![], resp))]));
        let mut msgs = vec![Message::user_text("fix the parser")];
        for i in 0..8 {
            msgs.push(Message {
                role: Role::Assistant,
                content: vec![ContentBlock::Text {
                    text: format!("analysis step {i} {}", "a".repeat(300)),
                }],
            });
            msgs.push(Message::user_text(format!("follow-up {i}")));
        }

        let (before, after) = compact_with_provider(Some(&mock), &mut msgs, 200)
            .await
            .unwrap();
        assert!(after < before);
        let has_summary = msgs.iter().any(|m| {
            m.content.iter().any(|b| match b {
                ContentBlock::Text { text } => text.contains("Goal: fix parser."),
                _ => false,
            })
        });
        assert!(has_summary);
    }
}
