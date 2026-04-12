//! AWS Bedrock Converse API client.

use std::collections::HashMap;

use aws_sdk_bedrockruntime::types::{
    ContentBlock, ConversationRole, ConverseOutput, Message, SystemContentBlock, Tool,
    ToolConfiguration, ToolInputSchema, ToolSpecification,
};
use aws_smithy_types::Document;

use crate::config::AiConfig;
use crate::legal_actions::LegalAction;

pub struct BedrockClient {
    client: aws_sdk_bedrockruntime::Client,
    model_id: String,
}

pub struct ConversationResponse {
    pub thinking: Option<String>,
    pub tool_use: Option<ToolUseResult>,
    pub text: Option<String>,
}

pub struct ToolUseResult {
    pub name: String,
    pub input: serde_json::Value,
}

impl BedrockClient {
    pub async fn new(config: &AiConfig) -> Result<Self, Box<dyn std::error::Error>> {
        let sdk_config = aws_config::defaults(aws_config::BehaviorVersion::latest())
            .region(aws_sdk_bedrockruntime::config::Region::new(
                config.region.clone(),
            ))
            .load()
            .await;
        let client = aws_sdk_bedrockruntime::Client::new(&sdk_config);
        Ok(Self {
            client,
            model_id: config.model_id.clone(),
        })
    }

    pub async fn converse(
        &self,
        system_prompt: &str,
        user_message: &str,
        legal_actions: &[LegalAction],
    ) -> Result<ConversationResponse, Box<dyn std::error::Error>> {
        // Build tool definitions from legal actions
        let tools: Vec<Tool> = legal_actions
            .iter()
            .map(|la| {
                // Build an empty JSON object schema using Document types
                let mut schema_map = HashMap::new();
                schema_map.insert("type".to_string(), Document::String("object".to_string()));
                schema_map.insert("properties".to_string(), Document::Object(HashMap::new()));
                schema_map.insert("required".to_string(), Document::Array(vec![]));
                let schema_doc = Document::Object(schema_map);

                Tool::ToolSpec(
                    ToolSpecification::builder()
                        .name(&la.tool_name)
                        .description(&la.description)
                        .input_schema(ToolInputSchema::Json(schema_doc))
                        .build()
                        .expect("valid tool spec"),
                )
            })
            .collect();

        let tool_config = ToolConfiguration::builder()
            .set_tools(Some(tools))
            .build()
            .expect("valid tool config");

        let system = SystemContentBlock::Text(system_prompt.to_string());

        let user_msg = Message::builder()
            .role(ConversationRole::User)
            .content(ContentBlock::Text(user_message.to_string()))
            .build()
            .expect("valid message");

        let response = self
            .client
            .converse()
            .model_id(&self.model_id)
            .system(system)
            .messages(user_msg)
            .tool_config(tool_config)
            .send()
            .await?;

        // Parse the response
        let mut result = ConversationResponse {
            thinking: None,
            tool_use: None,
            text: None,
        };

        if let Some(ConverseOutput::Message(msg)) = response.output() {
            for content in msg.content() {
                match content {
                    ContentBlock::Text(t) => {
                        result.text = Some(t.clone());
                    }
                    ContentBlock::ToolUse(tu) => {
                        // Convert Document input to serde_json::Value
                        let input_json = document_to_json(tu.input());
                        result.tool_use = Some(ToolUseResult {
                            name: tu.name().to_string(),
                            input: input_json,
                        });
                    }
                    _ => {}
                }
            }
        }

        Ok(result)
    }
}

/// Convert an aws_smithy_types::Document to serde_json::Value.
fn document_to_json(doc: &Document) -> serde_json::Value {
    match doc {
        Document::Object(map) => {
            let obj: serde_json::Map<String, serde_json::Value> = map
                .iter()
                .map(|(k, v)| (k.clone(), document_to_json(v)))
                .collect();
            serde_json::Value::Object(obj)
        }
        Document::Array(arr) => {
            serde_json::Value::Array(arr.iter().map(document_to_json).collect())
        }
        Document::String(s) => serde_json::Value::String(s.clone()),
        Document::Bool(b) => serde_json::Value::Bool(*b),
        Document::Number(n) => {
            // aws_smithy_types::Number can be integer or float
            if let Ok(i) = n.to_f64_lossy().to_string().parse::<i64>() {
                serde_json::Value::Number(serde_json::Number::from(i))
            } else {
                serde_json::json!(n.to_f64_lossy())
            }
        }
        Document::Null => serde_json::Value::Null,
    }
}
