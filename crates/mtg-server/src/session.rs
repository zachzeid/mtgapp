//! Game session -- runs the engine for a room.

use std::collections::HashMap;
use std::sync::Arc;

use tokio::sync::mpsc;

use mtg_cards::store::CardStore;
use mtg_engine::action::apply_action;
use mtg_engine::game::{new_game, GameConfig, GameState};
use mtg_engine::zones::draw_opening_hands;
use mtg_types::action::Action;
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

    let mut action_rx = start_info.action_rx;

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

    println!(
        "Game loop starting. Players: {:?}, Objects: {}, Battlefield: {}",
        players.iter().map(|p| &p.name).collect::<Vec<_>>(),
        state.objects.len(),
        state.battlefield.len()
    );

    // Main game loop — receive actions and process them
    loop {
        if state.game_over {
            let winner_name = state.winner.map(|w| {
                players
                    .iter()
                    .find(|p| p.player_id == w)
                    .map(|p| p.name.clone())
                    .unwrap_or_else(|| format!("Player {}", w.0 + 1))
            });
            for player in &players {
                let _ = player.sender.send(ServerMessage::GameOver {
                    winner: winner_name.clone(),
                    reason: "Game ended".to_string(),
                });
            }
            break;
        }

        // Determine who needs to act
        let acting_player = if let Some(prompt) = &state.prompt {
            prompt.player
        } else if let Some(holder) = state.priority_holder() {
            holder
        } else {
            break;
        };

        println!(
            "Waiting for action from Player {} (phase: {:?}, step: {:?})",
            acting_player.0, state.turn_phase.phase, state.turn_phase.step
        );

        // Wait for an action from the acting player (with timeout)
        // 5 second timeout — if player doesn't act, auto-pass
        // (prevents game stalling when AI fails to connect)
        let recv_result = tokio::time::timeout(
            std::time::Duration::from_secs(5),
            action_rx.recv(),
        )
        .await;

        let (sender_id, action) = match recv_result {
            Ok(Some(msg)) => msg,
            Ok(None) => {
                println!("All action senders dropped — clients disconnected");
                break;
            }
            Err(_) => {
                // Timeout — auto-pass for the acting player
                println!(
                    "Timeout waiting for Player {}. Auto-passing.",
                    acting_player.0
                );
                (acting_player, Action::PassPriority)
            }
        };

        println!(
            "Received action from Player {}: {:?}",
            sender_id.0, action
        );

        if sender_id != acting_player {
            // Wrong player — send error
            if let Some(p) = players.iter().find(|p| p.player_id == sender_id) {
                let _ = p.sender.send(ServerMessage::Error {
                    message: "It's not your turn to act".to_string(),
                });
            }
            continue;
        }

        // Apply the action
        match apply_action(&state, acting_player, &action) {
            Ok(new_state) => {
                println!(
                    "Action applied successfully. Life: P1={} P2={}. Battlefield: {}",
                    new_state.players[0].life,
                    new_state.players[1].life,
                    new_state.battlefield.len()
                );
                // Notify opponent of the action
                let acting_name = players
                    .iter()
                    .find(|p| p.player_id == acting_player)
                    .map(|p| p.name.clone())
                    .unwrap_or_default();
                let description = describe_action(&state, &action, &acting_name);
                for player in &players {
                    if player.player_id != acting_player {
                        let _ = player.sender.send(ServerMessage::OpponentAction {
                            description: description.clone(),
                        });
                    }
                }

                state = new_state;
                broadcast_state(&state, &players);
            }
            Err(e) => {
                println!("Action FAILED: {}", e);
                if let Some(p) = players.iter().find(|p| p.player_id == acting_player) {
                    let _ = p.sender.send(ServerMessage::Error {
                        message: e.to_string(),
                    });
                }
            }
        }
    }

    println!("Game session ended for room {}", start_info.code);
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

/// Produce a human-readable description of an action for the opponent's log.
fn describe_action(state: &GameState, action: &Action, player_name: &str) -> String {
    match action {
        Action::PassPriority => format!("{} passed priority", player_name),
        Action::PlayLand(obj_id) => {
            let name = state
                .object(*obj_id)
                .and_then(|o| state.card(o.card_id))
                .map(|c| c.name.clone())
                .unwrap_or_else(|| "a land".to_string());
            format!("{} played {}", player_name, name)
        }
        Action::CastSpell(obj_id, _targets) => {
            let name = state
                .object(*obj_id)
                .and_then(|o| state.card(o.card_id))
                .map(|c| c.name.clone())
                .unwrap_or_else(|| "a spell".to_string());
            format!("{} cast {}", player_name, name)
        }
        Action::ActivateAbility(obj_id, _, _) => {
            let name = state
                .object(*obj_id)
                .and_then(|o| state.card(o.card_id))
                .map(|c| c.name.clone())
                .unwrap_or_else(|| "a permanent".to_string());
            format!("{} activated ability of {}", player_name, name)
        }
        Action::DeclareAttackers(attackers) => {
            if attackers.is_empty() {
                format!("{} declared no attackers", player_name)
            } else {
                let names: Vec<String> = attackers
                    .iter()
                    .map(|(id, _)| {
                        state
                            .object(*id)
                            .and_then(|o| state.card(o.card_id))
                            .map(|c| c.name.clone())
                            .unwrap_or_else(|| "unknown".to_string())
                    })
                    .collect();
                format!("{} attacked with: {}", player_name, names.join(", "))
            }
        }
        Action::DeclareBlockers(blockers) => {
            if blockers.is_empty() {
                format!("{} declared no blockers", player_name)
            } else {
                format!("{} declared {} blocker(s)", player_name, blockers.len())
            }
        }
        Action::MakeChoice(_) => format!("{} made a choice", player_name),
        Action::Concede => format!("{} conceded", player_name),
        _ => format!("{} took an action", player_name),
    }
}
