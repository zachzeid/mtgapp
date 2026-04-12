//! AWS Bedrock Converse API client.
// Stub — implemented in next task

use crate::config::AiConfig;

pub struct BedrockClient {
    _config: AiConfig,
}

impl BedrockClient {
    pub async fn new(config: AiConfig) -> Result<Self, Box<dyn std::error::Error>> {
        Ok(Self { _config: config })
    }
}
