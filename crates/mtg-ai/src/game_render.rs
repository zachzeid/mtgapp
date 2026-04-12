//! Render game state to text for the LLM.
// Stub — implemented in next task

use mtg_engine::game::GameState;
use mtg_types::player::PlayerId;

/// Render the game state from a specific player's perspective.
pub fn render_game_state(_state: &GameState, player_id: PlayerId) -> String {
    format!(
        "Game state rendering not yet implemented for player {}",
        player_id.0
    )
}
