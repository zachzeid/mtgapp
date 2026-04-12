//! AI player that uses Bedrock to choose actions.

use crate::bedrock::BedrockClient;
use crate::config::AiConfig;
use crate::game_render;
use crate::legal_actions;
use mtg_engine::game::GameState;
use mtg_types::action::Action;
use mtg_types::player::PlayerId;

pub const SYSTEM_PROMPT: &str = r#"You are an expert Magic: The Gathering player. You are playing a game and must choose actions to win.

Key rules:
- Play lands to generate mana (tap lands with tap_for_mana tools before casting spells)
- Cast creatures and spells using your mana
- Attack with creatures to deal damage to your opponent
- Block opponent's attacking creatures to prevent damage
- Reduce your opponent's life to 0 to win

Strategy tips:
- Play a land every turn if you have one
- Tap lands for mana before casting spells
- Cast creatures when you have mana available
- Attack with creatures when favorable
- Keep mana open for instants when passing priority
- Don't pass priority if you have useful actions to take (like playing lands or tapping for mana)

Choose the best action from the available tools."#;

pub struct AiPlayer {
    client: BedrockClient,
    pub show_thoughts: bool,
}

impl AiPlayer {
    pub fn client_ref(&self) -> &crate::bedrock::BedrockClient {
        &self.client
    }

    pub async fn new(config: AiConfig) -> Result<Self, Box<dyn std::error::Error>> {
        let show_thoughts = config.show_thoughts;
        let client = BedrockClient::new(&config).await?;
        Ok(Self {
            client,
            show_thoughts,
        })
    }

    /// Choose an action for the given game state and player.
    pub async fn choose_action(
        &self,
        state: &GameState,
        player_id: PlayerId,
    ) -> Result<Action, Box<dyn std::error::Error>> {
        let game_text = game_render::render_game_state(state, player_id);
        let legal = legal_actions::enumerate_legal_actions(state, player_id);

        if legal.is_empty() {
            return Ok(Action::PassPriority);
        }

        // If only option is pass, just pass (don't waste an API call)
        if legal.len() == 1 {
            return Ok(legal[0].action.clone());
        }

        let response = self
            .client
            .converse(SYSTEM_PROMPT, &game_text, &legal)
            .await?;

        // Display thinking if enabled
        if self.show_thoughts {
            if let Some(ref thinking) = response.text {
                println!("  AI thinks: {}", thinking);
            }
        }

        // Match tool use to a legal action
        if let Some(tool_use) = response.tool_use {
            if let Some(la) = legal.iter().find(|la| la.tool_name == tool_use.name) {
                return Ok(la.action.clone());
            }
            // If no exact match, try prefix match
            if let Some(la) = legal
                .iter()
                .find(|la| tool_use.name.starts_with(&la.tool_name))
            {
                return Ok(la.action.clone());
            }
            eprintln!(
                "  AI chose unknown tool: {}. Passing priority.",
                tool_use.name
            );
        }

        // Fallback: pass priority
        Ok(Action::PassPriority)
    }
}
