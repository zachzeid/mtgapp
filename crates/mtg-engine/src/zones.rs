use mtg_types::error::GameError;
use mtg_types::object::{GameObject, GameObjectId};
use mtg_types::player::PlayerId;
use mtg_types::zone::Zone;

use crate::game::GameState;

pub fn move_object(
    state: &mut GameState,
    old_id: GameObjectId,
    destination: Zone,
) -> Result<GameObjectId, GameError> {
    let old_obj = state
        .objects
        .get(&old_id)
        .ok_or(GameError::ObjectNotFound(old_id))?
        .clone();

    // Check replacement effects for this zone transition
    let final_destination =
        match crate::replacement::check_zone_replacement(state, old_id, destination) {
            mtg_types::replacement::ZoneReplacementResult::Proceed(dest) => dest,
            mtg_types::replacement::ZoneReplacementResult::NeedsPrompt {
                obj_id,
                original_destination,
            } => {
                // Set prompt for commander zone choice
                if let Some(obj) = state.objects.get(&obj_id) {
                    let card_name = state
                        .card_registry
                        .get(&obj.card_id)
                        .map(|c| c.name.clone())
                        .unwrap_or_else(|| "Unknown".to_string());
                    state.prompt = Some(mtg_types::prompt::EnginePrompt {
                        player: obj.owner,
                        kind: mtg_types::prompt::PromptKind::CommanderZoneChoice {
                            commander_name: card_name,
                            commander_obj_id: obj_id,
                            original_destination,
                        },
                    });
                }
                // For now, proceed with original destination — the prompt will be resolved later
                destination
            }
        };

    let source = old_obj.zone;
    remove_from_zone_tracking(state, old_id, source);

    if source == Zone::Battlefield {
        crate::effects::remove_effects_from_source(state, old_id);
    }

    let new_id = state.new_object_id();
    let mut new_obj = GameObject::new(new_id, old_obj.card_id, old_obj.owner, final_destination);
    new_obj.controller = old_obj.controller;

    if final_destination == Zone::Battlefield {
        new_obj.summoning_sick = true;
        new_obj.tapped = false;
        new_obj.damage_marked = 0;
    }

    new_obj.times_cast_from_command = old_obj.times_cast_from_command;
    new_obj.is_token = old_obj.is_token;

    add_to_zone_tracking(state, new_id, final_destination, old_obj.owner);

    state.objects.remove(&old_id);
    state.objects.insert(new_id, new_obj);

    Ok(new_id)
}

fn remove_from_zone_tracking(state: &mut GameState, id: GameObjectId, zone: Zone) {
    match zone {
        Zone::Library => {
            for player in &mut state.players {
                player.library.retain(|&oid| oid != id);
            }
        }
        Zone::Hand => {
            for player in &mut state.players {
                player.hand.retain(|&oid| oid != id);
            }
        }
        Zone::Graveyard => {
            for player in &mut state.players {
                player.graveyard.retain(|&oid| oid != id);
            }
        }
        Zone::Battlefield => {
            state.battlefield.retain(|&oid| oid != id);
        }
        Zone::Stack => {
            state.stack.retain(|item| item.source != id);
        }
        Zone::Exile => {
            state.exile.retain(|&oid| oid != id);
        }
        Zone::Command => {
            state.command_zone.retain(|&oid| oid != id);
        }
    }
}

fn add_to_zone_tracking(state: &mut GameState, id: GameObjectId, zone: Zone, owner: PlayerId) {
    match zone {
        Zone::Library => {
            state.players[owner.0 as usize].library.push(id);
        }
        Zone::Hand => {
            state.players[owner.0 as usize].hand.push(id);
        }
        Zone::Graveyard => {
            state.players[owner.0 as usize].graveyard.push(id);
        }
        Zone::Battlefield => {
            state.battlefield.push(id);
        }
        Zone::Stack => {
            // Stack items are managed via StackItem, not raw GameObjectId;
            // callers that move objects to the stack must create StackItems directly.
        }
        Zone::Exile => {
            state.exile.push(id);
        }
        Zone::Command => {
            state.command_zone.push(id);
        }
    }
}

pub fn draw_card(state: &mut GameState, player_id: PlayerId) -> Result<GameObjectId, GameError> {
    let player = &state.players[player_id.0 as usize];
    let top_card = player.library.last().copied().ok_or(GameError::GameOver)?;
    move_object(state, top_card, Zone::Hand)
}

pub fn draw_opening_hands(state: &mut GameState, hand_size: u32) -> Result<(), GameError> {
    let player_ids: Vec<PlayerId> = state.players.iter().map(|p| p.id).collect();
    for player_id in player_ids {
        for _ in 0..hand_size {
            draw_card(state, player_id)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{new_game, GameConfig};
    use mtg_types::card::{Card, CardId, CardType, Supertype};
    use mtg_types::color::ColorSet;
    use mtg_types::format::FormatRules;
    use mtg_types::mana::ManaCost;
    use std::collections::HashMap;

    fn test_game() -> GameState {
        let forest = Card {
            id: CardId(1),
            name: "Forest".to_string(),
            mana_cost: ManaCost::new(),
            supertypes: vec![Supertype::Basic],
            card_types: vec![CardType::Land],
            subtypes: vec!["Forest".to_string()],
            oracle_text: String::new(),
            power: None,
            toughness: None,
            loyalty: None,
            color_identity: ColorSet::new(),
            keywords: vec![],
            abilities: vec![],
        };
        let mut registry = HashMap::new();
        registry.insert(CardId(1), forest);

        let deck = vec![CardId(1); 10];
        let config = GameConfig {
            format_rules: FormatRules::standard(),
            players: vec![
                ("Alice".to_string(), deck.clone()),
                ("Bob".to_string(), deck),
            ],
            commanders: vec![None, None],
            seed: 42,
        };
        new_game(config, registry)
    }

    #[test]
    fn test_move_object_new_id() {
        let mut state = test_game();
        let old_id = state.players[0].library[0];
        let new_id = move_object(&mut state, old_id, Zone::Hand).unwrap();
        assert_ne!(old_id, new_id);
        assert!(!state.objects.contains_key(&old_id));
        assert!(state.objects.contains_key(&new_id));
        assert_eq!(state.objects.get(&new_id).unwrap().zone, Zone::Hand);
        assert!(state.players[0].hand.contains(&new_id));
    }

    #[test]
    fn test_move_to_battlefield_resets_state() {
        let mut state = test_game();
        let card_id = state.players[0].library[0];
        let new_id = move_object(&mut state, card_id, Zone::Battlefield).unwrap();
        let obj = state.objects.get(&new_id).unwrap();
        assert!(!obj.tapped);
        assert!(obj.summoning_sick);
        assert_eq!(obj.damage_marked, 0);
    }

    #[test]
    fn test_draw_card() {
        let mut state = test_game();
        let lib_size = state.players[0].library.len();
        let drawn = draw_card(&mut state, PlayerId(0)).unwrap();
        assert_eq!(state.players[0].library.len(), lib_size - 1);
        assert!(state.players[0].hand.contains(&drawn));
    }

    #[test]
    fn test_draw_opening_hands() {
        let mut state = test_game();
        draw_opening_hands(&mut state, 7).unwrap();
        assert_eq!(state.players[0].hand.len(), 7);
        assert_eq!(state.players[1].hand.len(), 7);
        assert_eq!(state.players[0].library.len(), 3);
    }

    #[test]
    fn test_move_nonexistent_object() {
        let mut state = test_game();
        let result = move_object(&mut state, GameObjectId(9999), Zone::Hand);
        assert!(result.is_err());
    }
}
