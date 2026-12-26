use crate::types::TokenUsage;

/// Per-model token pricing (USD per million tokens) and context window metadata.
#[derive(Debug, Clone, Copy)]
pub struct ModelSpec {
    pub context_limit: usize,
    pub input_per_m: f64,
    pub output_per_m: f64,
    pub cache_read_per_m: f64,
    pub cache_write_per_m: f64,
}

const DEFAULT_SPEC: ModelSpec = ModelSpec {
    context_limit: 160_000,
    input_per_m: 3.0,
    output_per_m: 15.0,
    cache_read_per_m: 0.30,
    cache_write_per_m: 3.75,
};

/// Returns best-effort context window and pricing metadata for `model`.
pub fn model_spec(model: &str) -> ModelSpec {
    let m = model.to_ascii_lowercase();
    if m.contains("claude-opus") || m.contains("opus-4") {
        ModelSpec {
            context_limit: 200_000,
            input_per_m: 15.0,
            output_per_m: 75.0,
            cache_read_per_m: 1.50,
            cache_write_per_m: 18.75,
        }
    } else if m.contains("claude-haiku") || m.contains("haiku") {
        ModelSpec {
            context_limit: 200_000,
            input_per_m: 0.80,
            output_per_m: 4.0,
            cache_read_per_m: 0.08,
            cache_write_per_m: 1.0,
        }
    } else if m.contains("claude") || m.contains("sonnet") {
        ModelSpec {
            context_limit: 200_000,
            input_per_m: 3.0,
            output_per_m: 15.0,
            cache_read_per_m: 0.30,
            cache_write_per_m: 3.75,
        }
    } else if m.contains("gpt-4.1-mini") || m.contains("gpt-4o-mini") || m.contains("o4-mini") {
        ModelSpec {
            context_limit: 200_000,
            input_per_m: 0.40,
            output_per_m: 1.60,
            cache_read_per_m: 0.10,
            cache_write_per_m: 0.40,
        }
    } else if m.contains("gpt-4.1") || m.contains("gpt-5") || m.contains("o3") {
        ModelSpec {
            context_limit: 200_000,
            input_per_m: 2.0,
            output_per_m: 8.0,
            cache_read_per_m: 0.50,
            cache_write_per_m: 2.0,
        }
    } else if m.contains("gemini-2.5-flash") || m.contains("gemini-2.0-flash") {
        ModelSpec {
            context_limit: 1_000_000,
            input_per_m: 0.15,
            output_per_m: 0.60,
            cache_read_per_m: 0.04,
            cache_write_per_m: 0.15,
        }
    } else if m.contains("gemini") {
        ModelSpec {
            context_limit: 1_000_000,
            input_per_m: 1.25,
            output_per_m: 10.0,
            cache_read_per_m: 0.31,
            cache_write_per_m: 1.25,
        }
    } else if m.contains("deepseek") {
        ModelSpec {
            context_limit: 128_000,
            input_per_m: 0.27,
            output_per_m: 1.10,
            cache_read_per_m: 0.07,
            cache_write_per_m: 0.27,
        }
    } else if m.contains("glm") {
        ModelSpec {
            context_limit: 128_000,
            input_per_m: 0.50,
            output_per_m: 2.0,
            cache_read_per_m: 0.10,
            cache_write_per_m: 0.50,
        }
    } else if m.contains("qwen") || m.contains("llama") || m.contains("mistral") {
        ModelSpec {
            context_limit: 64_000,
            input_per_m: 0.0,
            output_per_m: 0.0,
            cache_read_per_m: 0.0,
            cache_write_per_m: 0.0,
        }
    } else {
        DEFAULT_SPEC
    }
}

/// Returns the model-aware context window limit in tokens.
pub fn context_limit_for(model: &str) -> usize {
    model_spec(model).context_limit
}

/// Estimates total USD cost for `usage` on `model`.
pub fn estimate_cost_usd(model: &str, usage: TokenUsage) -> f64 {
    let spec = model_spec(model);
    let m = 1_000_000.0;
    (usage.input as f64 / m) * spec.input_per_m
        + (usage.output as f64 / m) * spec.output_per_m
        + (usage.cache_read as f64 / m) * spec.cache_read_per_m
        + (usage.cache_write as f64 / m) * spec.cache_write_per_m
}

/// Formats a USD cost cleanly for status bars (`$0.0042` or `$1.23`).
pub fn format_cost(usd: f64) -> String {
    if usd < 0.0001 {
        "$0.00".to_string()
    } else if usd < 0.01 {
        format!("${usd:.4}")
    } else {
        format!("${usd:.2}")
    }
}

#[cfg(test)]
mod tests {
    use super::{context_limit_for, estimate_cost_usd, format_cost};
    use crate::types::TokenUsage;

    #[test]
    fn resolves_context_limits_and_cost() {
        assert_eq!(context_limit_for("gemini-2.5-pro"), 1_000_000);
        assert_eq!(context_limit_for("claude-sonnet-4-6"), 200_000);
        assert_eq!(context_limit_for("deepseek-chat"), 128_000);
        assert_eq!(context_limit_for("qwen2.5-coder:14b"), 64_000);

        let usage = TokenUsage {
            input: 1_000_000,
            output: 1_000_000,
            cache_read: 0,
            cache_write: 0,
        };
        let cost = estimate_cost_usd("claude-sonnet-4-6", usage);
        assert!((cost - 18.0).abs() < 1e-6);
        assert_eq!(format_cost(0.0), "$0.00");
        assert_eq!(format_cost(0.0042), "$0.0042");
        assert_eq!(format_cost(1.25), "$1.25");
    }
}
