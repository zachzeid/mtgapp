//! Player-perspective view generation.

use mtg_engine::game::GameState;
use mtg_types::player::PlayerId;

use crate::protocol::*;

/// Trait to abstract over player connection types.
pub trait HasPlayerInfo {
    fn player_id(&self) -> PlayerId;
    fn player_name(&self) -> &str;
}

/// Simple implementation for use in views.
pub struct PlayerInfo {
    pub id: PlayerId,
    pub name: String,
}

impl HasPlayerInfo for PlayerInfo {
    fn player_id(&self) -> PlayerId {
        self.id
    }
    fn player_name(&self) -> &str {
        &self.name
    }
}

pub fn create_game_state_view(
    state: &GameState,
    player_id: PlayerId,
    _player_name: &str,
    all_players: &[impl HasPlayerInfo],
) -> GameStateView {
    let player = state.player(player_id);

    // Build hand view (full details for this player)
    let your_hand: Vec<CardView> = player
        .hand
        .iter()
        .filter_map(|&obj_id| {
            let obj = state.object(obj_id)?;
            let card = state.card(obj.card_id)?;
            Some(card_to_view(obj_id.0, card))
        })
        .collect();

    // Mana pool
    let your_mana_pool = ManaPoolView {
        white: player.mana_pool.white,
        blue: player.mana_pool.blue,
        black: player.mana_pool.black,
        red: player.mana_pool.red,
        green: player.mana_pool.green,
        colorless: player.mana_pool.colorless,
    };

    // Graveyard
    let your_graveyard: Vec<CardView> = player
        .graveyard
        .iter()
        .filter_map(|&obj_id| {
            let obj = state.object(obj_id)?;
            let card = state.card(obj.card_id)?;
            Some(card_to_view(obj_id.0, card))
        })
        .collect();

    // Opponent info
    let opponent = state
        .turn_order
        .iter()
        .find(|&&id| id != player_id)
        .map(|&opp_id| {
            let opp = state.player(opp_id);
            let opp_name = all_players
                .iter()
                .find(|p| p.player_id() == opp_id)
                .map(|p| p.player_name().to_string())
                .unwrap_or_else(|| format!("Player {}", opp_id.0 + 1));
            let gy: Vec<CardView> = opp
                .graveyard
                .iter()
                .filter_map(|&obj_id| {
                    let obj = state.object(obj_id)?;
                    let card = state.card(obj.card_id)?;
                    Some(card_to_view(obj_id.0, card))
                })
                .collect();
            OpponentView {
                name: opp_name,
                life: opp.life,
                hand_size: opp.hand.len(),
                library_size: opp.library.len(),
                graveyard: gy,
            }
        })
        .unwrap_or(OpponentView {
            name: "Unknown".to_string(),
            life: 0,
            hand_size: 0,
            library_size: 0,
            graveyard: vec![],
        });

    // Battlefield
    let battlefield: Vec<PermanentView> = state
        .battlefield
        .iter()
        .filter_map(|&obj_id| {
            let obj = state.object(obj_id)?;
            let card = state.card(obj.card_id)?;
            let stats = mtg_engine::effects::calculate_effective_stats(state, obj_id);
            let controller = stats
                .as_ref()
                .map(|s| s.controller)
                .unwrap_or(obj.controller);
            let controller_name = if controller == player_id {
                "you".to_string()
            } else {
                all_players
                    .iter()
                    .find(|p| p.player_id() == controller)
                    .map(|p| p.player_name().to_string())
                    .unwrap_or_else(|| format!("Player {}", controller.0 + 1))
            };
            let keywords: Vec<String> = stats
                .as_ref()
                .map(|s| s.keywords.iter().map(|k| format!("{:?}", k)).collect())
                .unwrap_or_default();
            Some(PermanentView {
                object_id: obj_id.0,
                name: card.name.clone(),
                controller: controller_name,
                tapped: obj.tapped,
                power: stats.as_ref().map(|s| s.power),
                toughness: stats.as_ref().map(|s| s.toughness),
                keywords,
                summoning_sick: obj.summoning_sick,
                damage_marked: obj.damage_marked,
            })
        })
        .collect();

    // Stack
    let stack: Vec<StackItemView> = state
        .stack
        .iter()
        .rev()
        .map(|item| {
            let controller_name = if item.controller == player_id {
                "you".to_string()
            } else {
                all_players
                    .iter()
                    .find(|p| p.player_id() == item.controller)
                    .map(|p| p.player_name().to_string())
                    .unwrap_or_else(|| format!("Player {}", item.controller.0 + 1))
            };
            let source_name = state
                .object(item.source)
                .and_then(|o| state.card(o.card_id))
                .map(|c| c.name.clone())
                .unwrap_or_else(|| "Unknown".to_string());
            StackItemView {
                description: format!("{} ({})", source_name, item.description()),
                controller: controller_name,
            }
        })
        .collect();

    // Turn info
    let active_player_id = state.turn_order[state.active_player_index];
    let active_name = if active_player_id == player_id {
        "you".to_string()
    } else {
        all_players
            .iter()
            .find(|p| p.player_id() == active_player_id)
            .map(|p| p.player_name().to_string())
            .unwrap_or_else(|| "opponent".to_string())
    };

    let priority_name = state.priority_holder().map(|holder| {
        if holder == player_id {
            "you".to_string()
        } else {
            all_players
                .iter()
                .find(|p| p.player_id() == holder)
                .map(|p| p.player_name().to_string())
                .unwrap_or_else(|| "opponent".to_string())
        }
    });

    // Legal actions (only if this player has priority)
    let legal_actions = if state.priority_holder() == Some(player_id) {
        mtg_ai::legal_actions::enumerate_legal_actions(state, player_id)
            .into_iter()
            .map(|la| LegalActionView {
                tool_name: la.tool_name,
                description: la.description,
                action: la.action,
            })
            .collect()
    } else {
        vec![]
    };

    // Combat
    let combat = state.combat_state.as_ref().map(|cs| {
        let attackers = cs
            .attackers
            .iter()
            .map(|&(atk_id, ref target)| {
                let name = state
                    .object(atk_id)
                    .and_then(|o| state.card(o.card_id))
                    .map(|c| c.name.clone())
                    .unwrap_or_default();
                let target_str = match target {
                    mtg_types::action::AttackTarget::Player(pid) => {
                        if *pid == player_id {
                            "you".to_string()
                        } else {
                            format!("Player {}", pid.0 + 1)
                        }
                    }
                    mtg_types::action::AttackTarget::Planeswalker(id) => {
                        format!("Planeswalker {}", id.0)
                    }
                };
                let blockers: Vec<String> = cs
                    .blockers
                    .iter()
                    .filter(|&&(_, a)| a == atk_id)
                    .filter_map(|&(b, _)| {
                        state
                            .object(b)
                            .and_then(|o| state.card(o.card_id))
                            .map(|c| c.name.clone())
                    })
                    .collect();
                AttackerView {
                    name,
                    object_id: atk_id.0,
                    target: target_str,
                    blockers,
                }
            })
            .collect();
        CombatView { attackers }
    });

    // Winner
    let winner = state.winner.map(|w| {
        if w == player_id {
            "you".to_string()
        } else {
            all_players
                .iter()
                .find(|p| p.player_id() == w)
                .map(|p| p.player_name().to_string())
                .unwrap_or_else(|| format!("Player {}", w.0 + 1))
        }
    });

    GameStateView {
        your_player_index: player_id.0,
        your_life: player.life,
        your_hand,
        your_mana_pool,
        your_library_size: player.library.len(),
        your_graveyard,
        opponent,
        battlefield,
        stack,
        turn_number: state.turn_number,
        phase: format!("{:?}", state.turn_phase.phase),
        step: format!("{:?}", state.turn_phase.step),
        active_player: active_name,
        priority_holder: priority_name,
        legal_actions,
        combat,
        game_over: state.game_over,
        winner,
    }
}

fn card_to_view(object_id: u64, card: &mtg_types::card::Card) -> CardView {
    let cost = card
        .mana_cost
        .symbols
        .iter()
        .map(|s| match s {
            mtg_types::mana::ManaSymbol::Colored(c) => match c {
                mtg_types::color::Color::White => "{W}",
                mtg_types::color::Color::Blue => "{U}",
                mtg_types::color::Color::Black => "{B}",
                mtg_types::color::Color::Red => "{R}",
                mtg_types::color::Color::Green => "{G}",
            }
            .to_string(),
            mtg_types::mana::ManaSymbol::Generic(n) => format!("{{{}}}", n),
            mtg_types::mana::ManaSymbol::Colorless(n) => format!("{{C{}}}", n),
            mtg_types::mana::ManaSymbol::X => "{X}".to_string(),
        })
        .collect::<Vec<_>>()
        .join("");

    let mut type_parts = Vec::new();
    for st in &card.supertypes {
        type_parts.push(format!("{:?}", st));
    }
    for ct in &card.card_types {
        type_parts.push(format!("{:?}", ct));
    }
    if !card.subtypes.is_empty() {
        type_parts.push(format!("-- {}", card.subtypes.join(" ")));
    }

    let keywords: Vec<String> = card.keywords.iter().map(|k| format!("{:?}", k)).collect();

    CardView {
        object_id,
        name: card.name.clone(),
        mana_cost: cost,
        type_line: type_parts.join(" "),
        oracle_text: card.oracle_text.clone(),
        power: card.power,
        toughness: card.toughness,
        keywords,
    }
}
