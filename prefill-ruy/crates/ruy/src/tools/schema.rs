use serde::Serialize;
use serde_json::{Value, json};

#[derive(Debug, Clone, Serialize)]
pub struct ToolDefinition {
    pub name: &'static str,
    pub description: &'static str,
    pub input_schema: Value,
}

fn def(
    name: &'static str,
    description: &'static str,
    props: Value,
    req: &[&str],
) -> ToolDefinition {
    let input_schema = if req.is_empty() {
        json!({ "type": "object", "properties": props })
    } else {
        json!({ "type": "object", "properties": props, "required": req })
    };
    ToolDefinition {
        name,
        description,
        input_schema,
    }
}

/// Returns compact JSON schemas for the 6 built-in workspace tools.
#[cfg(test)]
pub fn tool_definitions() -> Vec<ToolDefinition> {
    tool_definitions_for(false, false, false)
}

/// Returns workspace tool schemas based on enabled capabilities.
pub fn tool_definitions_for(
    include_web: bool,
    include_subagent: bool,
    read_only_only: bool,
) -> Vec<ToolDefinition> {
    let s = json!({ "type": "string" });
    let i = json!({ "type": "integer" });
    let b = json!({ "type": "boolean" });
    let mut defs = vec![
        def(
            "read_file",
            "Read a UTF-8 file with line numbers.",
            json!({
                "path": s,
                "offset": { "type": "integer", "description": "1-based start line" },
                "limit": { "type": "integer", "description": "max lines (default 200)" }
            }),
            &["path"],
        ),
        def(
            "search",
            "Search text in workspace files.",
            json!({ "pattern": s, "path": s, "glob": s, "max_results": i }),
            &["pattern"],
        ),
        def(
            "list_dir",
            "List directory entries.",
            json!({ "path": s, "depth": i }),
            &[],
        ),
    ];
    if !read_only_only {
        defs.push(def(
            "write_file",
            "Create or overwrite a file atomically.",
            json!({ "path": s, "content": s }),
            &["path", "content"],
        ));
        defs.push(def(
            "edit_file",
            "Replace one unique match (or all with replace_all).",
            json!({ "path": s, "old_str": s, "new_str": s, "replace_all": b }),
            &["path", "old_str", "new_str"],
        ));
        defs.push(def(
            "bash",
            "Run a shell command in workspace root.",
            json!({
                "command": s,
                "timeout_secs": { "type": "integer", "description": "default 30, max 300" }
            }),
            &["command"],
        ));
    }
    if include_web {
        defs.push(def(
            "web_search",
            "Search the live internet for docs, APIs, or current information.",
            json!({ "query": s, "max_results": i }),
            &["query"],
        ));
        defs.push(def(
            "web_fetch",
            "Fetch an http(s) URL and return readable plain text.",
            json!({ "url": s }),
            &["url"],
        ));
    }
    if include_subagent && !read_only_only {
        defs.push(def(
            "subagent",
            "Delegate read-only codebase research to an isolated subagent.",
            json!({ "task": s, "max_turns": i }),
            &["task"],
        ));
    }
    defs
}
