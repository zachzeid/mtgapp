//! WebSocket message protocol — shared types for client and server messages.

use mtg_types::action::Action;
use serde::{Deserialize, Serialize};

/// Messages sent from client to server.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientMessage {
    Join {
        player_name: String,
        deck: Vec<String>, // card names
    },
    Action {
        action: Action,
    },
}

/// Messages sent from server to client.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMessage {
    Waiting {
        message: String,
    },
    GameState {
        state: Box<GameStateView>,
    },
    Error {
        message: String,
    },
    OpponentAction {
        description: String,
    },
    GameOver {
        winner: Option<String>,
        reason: String,
    },
}

/// Player-perspective view of the game state.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameStateView {
    pub your_player_index: u8,
    pub your_life: i32,
    pub your_hand: Vec<CardView>,
    pub your_mana_pool: ManaPoolView,
    pub your_library_size: usize,
    pub your_graveyard: Vec<CardView>,
    pub opponent: OpponentView,
    pub battlefield: Vec<PermanentView>,
    pub stack: Vec<StackItemView>,
    pub turn_number: u32,
    pub phase: String,
    pub step: String,
    pub active_player: String,
    pub priority_holder: Option<String>,
    pub legal_actions: Vec<LegalActionView>,
    pub combat: Option<CombatView>,
    pub game_over: bool,
    pub winner: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CardView {
    pub object_id: u64,
    pub name: String,
    pub mana_cost: String,
    pub type_line: String,
    pub oracle_text: String,
    pub power: Option<i32>,
    pub toughness: Option<i32>,
    pub keywords: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManaPoolView {
    pub white: u32,
    pub blue: u32,
    pub black: u32,
    pub red: u32,
    pub green: u32,
    pub colorless: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpponentView {
    pub name: String,
    pub life: i32,
    pub hand_size: usize,
    pub library_size: usize,
    pub graveyard: Vec<CardView>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PermanentView {
    pub object_id: u64,
    pub name: String,
    pub controller: String,
    pub tapped: bool,
    pub power: Option<i32>,
    pub toughness: Option<i32>,
    pub keywords: Vec<String>,
    pub summoning_sick: bool,
    pub damage_marked: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StackItemView {
    pub description: String,
    pub controller: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LegalActionView {
    pub tool_name: String,
    pub description: String,
    pub action: Action,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CombatView {
    pub attackers: Vec<AttackerView>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttackerView {
    pub name: String,
    pub object_id: u64,
    pub target: String,
    pub blockers: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_client_message_serde() {
        let msg = ClientMessage::Join {
            player_name: "Alice".to_string(),
            deck: vec!["Forest".to_string(), "Grizzly Bears".to_string()],
        };
        let json = serde_json::to_string(&msg).unwrap();
        let back: ClientMessage = serde_json::from_str(&json).unwrap();
        assert!(matches!(back, ClientMessage::Join { .. }));
    }

    #[test]
    fn test_server_message_serde() {
        let msg = ServerMessage::Waiting {
            message: "Waiting for opponent".to_string(),
        };
        let json = serde_json::to_string(&msg).unwrap();
        assert!(json.contains("waiting"));
    }

    #[test]
    fn test_action_message_roundtrip() {
        let msg = ClientMessage::Action {
            action: Action::PassPriority,
        };
        let json = serde_json::to_string(&msg).unwrap();
        let back: ClientMessage = serde_json::from_str(&json).unwrap();
        match back {
            ClientMessage::Action { action } => assert!(matches!(action, Action::PassPriority)),
            _ => panic!("wrong variant"),
        }
    }
}
