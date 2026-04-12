//! Game session -- runs the engine for a room.

use std::collections::HashMap;
use std::sync::Arc;

use tokio::sync::mpsc;

use mtg_cards::store::CardStore;
use mtg_engine::game::{new_game, GameConfig, GameState};
use mtg_engine::zones::draw_opening_hands;
use mtg_types::card::CardId;
use mtg_types::format::FormatRules;
use mtg_types::player::PlayerId;

use crate::protocol::ServerMessage;
use crate::room::GameStartInfo;
use crate::views::{self, HasPlayerInfo};

struct PlayerConn {
    player_id: PlayerId,
    name: String,
    sender: mpsc::UnboundedSender<ServerMessage>,
}

impl HasPlayerInfo for PlayerConn {
    fn player_id(&self) -> PlayerId {
        self.player_id
    }
    fn player_name(&self) -> &str {
        &self.name
    }
}

pub async fn run_game_session(start_info: GameStartInfo, card_store: Arc<CardStore>) {
    let mut players: Vec<PlayerConn> = Vec::new();
    let mut player_configs: Vec<(String, Vec<CardId>)> = Vec::new();

    for (i, (name, deck, sender)) in start_info.players.into_iter().enumerate() {
        players.push(PlayerConn {
            player_id: PlayerId(i as u8),
            name: name.clone(),
            sender,
        });
        player_configs.push((name, deck));
    }

    // Build card registry from the card store
    let registry: HashMap<CardId, _> = {
        let mut needed: std::collections::HashSet<CardId> = std::collections::HashSet::new();
        for (_, deck) in &player_configs {
            for id in deck {
                needed.insert(*id);
            }
        }
        card_store
            .all_cards()
            .iter()
            .filter(|(id, _)| needed.contains(id))
            .map(|(id, card)| (*id, card.clone()))
            .collect()
    };

    let config = GameConfig {
        format_rules: FormatRules::standard(),
        players: player_configs,
        commanders: vec![None; players.len()],
        seed: rand::random(),
    };

    let mut state = new_game(config, registry);
    if let Err(e) = draw_opening_hands(&mut state, 7) {
        eprintln!("Failed to draw opening hands: {}", e);
        return;
    }
    mtg_engine::turn_actions::execute_untap_step(&mut state);
    let _ = mtg_engine::priority::advance_step(&mut state);

    // Send initial state to both players
    broadcast_state(&state, &players);

    println!("Game started in room {}", start_info.code);

    // TODO: Implement action receive loop via channels.
    // The game loop will receive actions from players via channels,
    // apply them using mtg_engine::action::apply_action, and
    // broadcast updated state to both players after each action.
}

fn broadcast_state(state: &GameState, players: &[PlayerConn]) {
    for player in players {
        let view = views::create_game_state_view(state, player.player_id, &player.name, players);
        let msg = ServerMessage::GameState {
            state: Box::new(view),
        };
        let _ = player.sender.send(msg);
    }
}
