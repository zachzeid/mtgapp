//! AI player that uses Bedrock to choose actions.
// Stub — implemented in next task

use crate::bedrock::BedrockClient;
use crate::config::AiConfig;
use mtg_engine::game::GameState;
use mtg_types::action::Action;
use mtg_types::player::PlayerId;

pub struct AiPlayer {
    _client: BedrockClient,
    pub show_thoughts: bool,
}

impl AiPlayer {
    pub async fn new(config: AiConfig) -> Result<Self, Box<dyn std::error::Error>> {
        let show_thoughts = config.show_thoughts;
        let client = BedrockClient::new(config).await?;
        Ok(Self {
            _client: client,
            show_thoughts,
        })
    }

    /// Choose an action for the given game state and player.
    pub async fn choose_action(
        &self,
        _state: &GameState,
        _player_id: PlayerId,
    ) -> Result<Action, Box<dyn std::error::Error>> {
        // Stub — always pass priority
        Ok(Action::PassPriority)
    }
}
