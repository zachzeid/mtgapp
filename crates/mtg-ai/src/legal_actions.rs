//! Enumerate legal actions and convert to tool definitions.
// Stub — implemented in next task

use mtg_engine::game::GameState;
use mtg_types::action::Action;
use mtg_types::player::PlayerId;

/// A legal action with a description for the LLM.
#[derive(Debug, Clone)]
pub struct LegalAction {
    pub action: Action,
    pub tool_name: String,
    pub description: String,
}

/// Enumerate all legal actions for a player in the current game state.
pub fn enumerate_legal_actions(_state: &GameState, _player_id: PlayerId) -> Vec<LegalAction> {
    vec![] // Stub
}
