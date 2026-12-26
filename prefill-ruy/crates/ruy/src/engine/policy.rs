use std::collections::HashSet;

use crate::engine::permissions::RiskLevel;
use crate::error::RuyError;
use crate::tools::ToolCall;

/// Controls whether mutating tool calls pause for explicit user approval.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PermissionMode {
    #[default]
    AutoApprove,
    AutoEdit,
    Interactive,
    Plan,
}

impl PermissionMode {
    pub fn parse(raw: &str) -> Result<Self, RuyError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "plan" | "read-only" | "readonly" => Ok(Self::Plan),
            "ask" | "interactive" => Ok(Self::Interactive),
            "build" | "auto-edit" | "autoedit" | "edit" => Ok(Self::AutoEdit),
            "auto" | "yolo" | "auto-approve" => Ok(Self::AutoApprove),
            _ => Err(RuyError::InvalidArg(format!(
                "invalid permission mode '{raw}' (expected plan|ask|build|auto)"
            ))),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Plan => "plan",
            Self::Interactive => "ask",
            Self::AutoEdit => "build",
            Self::AutoApprove => "auto",
        }
    }

    pub fn cycle_next(self) -> Self {
        match self {
            Self::Plan => Self::Interactive,
            Self::Interactive => Self::AutoEdit,
            Self::AutoEdit => Self::AutoApprove,
            Self::AutoApprove => Self::Plan,
        }
    }
}

/// Session-scoped allowlist populated when the user picks `[a] Always allow`.
#[derive(Debug, Clone, Default)]
pub struct SessionAllowlist {
    tools: HashSet<String>,
    bash_prefixes: HashSet<String>,
}

impl SessionAllowlist {
    pub fn allow_call(&mut self, call: &ToolCall) {
        if call.name == "bash" {
            if let Some(prefix) = bash_approval_key(call) {
                self.bash_prefixes.insert(prefix);
            }
        } else {
            self.tools.insert(call.name.clone());
        }
    }

    pub fn is_allowed(&self, call: &ToolCall) -> bool {
        if call.name == "bash" {
            bash_approval_key(call).is_some_and(|p| self.bash_prefixes.contains(&p))
        } else {
            self.tools.contains(&call.name)
        }
    }
}

fn bash_approval_key(call: &ToolCall) -> Option<String> {
    let cmd = call.input.get("command")?.as_str()?.trim();
    let mut parts = cmd.split_whitespace();
    let first = parts.next()?;
    let key = match parts.next() {
        Some(second) if matches!(first, "cargo" | "git" | "npm" | "pnpm" | "pytest" | "go") => {
            format!("{first} {second}")
        }
        _ => first.to_string(),
    };
    Some(key)
}

/// Evaluates whether a specific tool call is auto-allowed, denied by Plan mode, or needs approval.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApprovalPolicy {
    Allow,
    Ask,
    DenyPlanMode,
}

pub fn evaluate_policy(
    mode: PermissionMode,
    call: &ToolCall,
    risk: RiskLevel,
    allowlist: &SessionAllowlist,
) -> ApprovalPolicy {
    if risk == RiskLevel::ReadOnly {
        return ApprovalPolicy::Allow;
    }
    match mode {
        PermissionMode::AutoApprove => ApprovalPolicy::Allow,
        PermissionMode::Plan => ApprovalPolicy::DenyPlanMode,
        PermissionMode::AutoEdit => {
            if matches!(call.name.as_str(), "edit_file" | "write_file")
                || (risk != RiskLevel::Destructive && allowlist.is_allowed(call))
            {
                ApprovalPolicy::Allow
            } else {
                ApprovalPolicy::Ask
            }
        }
        PermissionMode::Interactive => {
            if risk != RiskLevel::Destructive && allowlist.is_allowed(call) {
                ApprovalPolicy::Allow
            } else {
                ApprovalPolicy::Ask
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{ApprovalPolicy, PermissionMode, SessionAllowlist, evaluate_policy};
    use crate::engine::permissions::RiskLevel;
    use crate::tools::ToolCall;

    #[test]
    fn evaluates_plan_auto_edit_and_session_allowlist() {
        let edit = ToolCall {
            id: "1".into(),
            name: "edit_file".into(),
            input: json!({ "path": "a.rs" }),
        };
        let test_cmd = ToolCall {
            id: "2".into(),
            name: "bash".into(),
            input: json!({ "command": "cargo test -p ruy" }),
        };
        let mut allow = SessionAllowlist::default();

        assert_eq!(
            evaluate_policy(PermissionMode::Plan, &edit, RiskLevel::Write, &allow),
            ApprovalPolicy::DenyPlanMode
        );
        assert_eq!(
            evaluate_policy(PermissionMode::AutoEdit, &edit, RiskLevel::Write, &allow),
            ApprovalPolicy::Allow
        );
        assert_eq!(
            evaluate_policy(
                PermissionMode::Interactive,
                &test_cmd,
                RiskLevel::Write,
                &allow
            ),
            ApprovalPolicy::Ask
        );

        allow.allow_call(&test_cmd);
        assert_eq!(
            evaluate_policy(
                PermissionMode::Interactive,
                &test_cmd,
                RiskLevel::Write,
                &allow
            ),
            ApprovalPolicy::Allow
        );
        // Destructive commands are never bypassed by session allowlist.
        assert_eq!(
            evaluate_policy(
                PermissionMode::Interactive,
                &test_cmd,
                RiskLevel::Destructive,
                &allow
            ),
            ApprovalPolicy::Ask
        );
    }
}
