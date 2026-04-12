/// Configuration for the AI player.
#[derive(Debug, Clone)]
pub struct AiConfig {
    /// Bedrock model ID (e.g., "us.anthropic.claude-sonnet-4-20250514-v1:0")
    pub model_id: String,
    /// AWS region
    pub region: String,
    /// Whether to display AI reasoning
    pub show_thoughts: bool,
}

impl Default for AiConfig {
    fn default() -> Self {
        Self {
            model_id: "us.anthropic.claude-sonnet-4-20250514-v1:0".to_string(),
            region: "us-east-1".to_string(),
            show_thoughts: false,
        }
    }
}
