use mtg_types::object::GameObjectId;
use mtg_types::player::PlayerId;
use mtg_types::replacement::{
    ETBFilter, ReplacementEffect, ReplacementType, ZoneReplacementResult,
};
use mtg_types::zone::Zone;

use crate::game::GameState;

/// Check if any replacement effects modify a zone transition.
/// Called before move_object executes.
pub fn check_zone_replacement(
    state: &GameState,
    obj_id: GameObjectId,
    destination: Zone,
) -> ZoneReplacementResult {
    // Check commander zone choice: commander going to graveyard or exile
    if destination == Zone::Graveyard || destination == Zone::Exile {
        if let Some(obj) = state.objects.get(&obj_id) {
            let card_id = obj.card_id;
            for replacement in &state.replacement_effects {
                if let ReplacementType::CommanderZoneChoice {
                    commander_card_id,
                    owner,
                } = &replacement.replacement
                {
                    if *commander_card_id == card_id && *owner == obj.owner {
                        return ZoneReplacementResult::NeedsPrompt {
                            obj_id,
                            original_destination: destination,
                        };
                    }
                }
            }
        }
    }

    // Check redirect zone effects
    for replacement in &state.replacement_effects {
        if let ReplacementType::RedirectZone {
            affected_object,
            original_destination,
            new_destination,
        } = &replacement.replacement
        {
            if *original_destination == destination
                && (affected_object.is_none() || *affected_object == Some(obj_id))
            {
                return ZoneReplacementResult::Proceed(*new_destination);
            }
        }
    }

    ZoneReplacementResult::Proceed(destination)
}

/// Apply ETB modifications to a permanent that just entered the battlefield.
/// Checks for "enters tapped" and "enters with counters" replacements.
pub fn apply_etb_modifications(state: &mut GameState, obj_id: GameObjectId) {
    let card_id = match state.objects.get(&obj_id) {
        Some(obj) => obj.card_id,
        None => return,
    };

    // Check card's own abilities for self-ETB replacements
    if let Some(card) = state.card_registry.get(&card_id).cloned() {
        for ability in &card.abilities {
            if let mtg_types::ability::AbilityDef::Static(static_ab) = ability {
                check_static_etb_replacement(state, obj_id, &static_ab.effect);
            }
        }
    }

    // Check registered replacement effects from other permanents
    let replacements: Vec<ReplacementEffect> = state.replacement_effects.clone();
    for replacement in &replacements {
        match &replacement.replacement {
            ReplacementType::EntersTapped { affected } => {
                if etb_filter_matches(state, obj_id, affected, replacement.source) {
                    if let Some(obj) = state.objects.get_mut(&obj_id) {
                        obj.tapped = true;
                    }
                }
            }
            ReplacementType::EntersWithCounters {
                affected,
                counter_type,
                count,
            } => {
                if etb_filter_matches(state, obj_id, affected, replacement.source) {
                    if let Some(obj) = state.objects.get_mut(&obj_id) {
                        obj.add_counters(*counter_type, *count);
                    }
                }
            }
            _ => {}
        }
    }
}

/// Check if a static ability's effect represents an ETB replacement.
fn check_static_etb_replacement(
    state: &mut GameState,
    obj_id: GameObjectId,
    effect: &mtg_types::effect::Effect,
) {
    match effect {
        mtg_types::effect::Effect::Tap { target } => {
            // "enters tapped" encoded as a static Tap effect targeting source
            if matches!(target, mtg_types::effect::TargetRef::Source) {
                if let Some(obj) = state.objects.get_mut(&obj_id) {
                    obj.tapped = true;
                }
            }
        }
        mtg_types::effect::Effect::PutCounters {
            target,
            counter_type,
            count,
        } => {
            // "enters with N counters" encoded as a static PutCounters targeting source
            if matches!(target, mtg_types::effect::TargetRef::Source) {
                if let Some(obj) = state.objects.get_mut(&obj_id) {
                    obj.add_counters(*counter_type, *count);
                }
            }
        }
        _ => {}
    }
}

/// Check if an ETB filter matches a specific object.
fn etb_filter_matches(
    _state: &GameState,
    obj_id: GameObjectId,
    filter: &ETBFilter,
    source: GameObjectId,
) -> bool {
    match filter {
        ETBFilter::Source => obj_id == source,
        ETBFilter::Matching(_card_filter) => {
            // Full filter matching — simplified for now
            false
        }
    }
}

/// Check if any replacement effects prevent damage.
/// Returns the amount of damage after prevention (may be 0).
pub fn check_damage_replacement(
    state: &GameState,
    _source: GameObjectId,
    target_object: Option<GameObjectId>,
    target_player: Option<PlayerId>,
    amount: u32,
) -> u32 {
    for replacement in &state.replacement_effects {
        if let ReplacementType::PreventDamage {
            target_object: prevent_obj,
            target_player: prevent_player,
        } = &replacement.replacement
        {
            let matches = match (prevent_obj, prevent_player, target_object, target_player) {
                (Some(po), _, Some(to), _) => *po == to,
                (_, Some(pp), _, Some(tp)) => *pp == tp,
                (None, None, _, _) => true, // prevent all damage
                _ => false,
            };
            if matches {
                return 0;
            }
        }
    }
    amount
}

/// Register commander zone replacement effects for Commander format.
pub fn register_commander_replacements(state: &mut GameState) {
    for player in &state.players {
        if let Some(commander_card_id) = player.commander {
            // Find the commander object
            let commander_obj_id = state
                .objects
                .values()
                .find(|obj| obj.card_id == commander_card_id && obj.owner == player.id)
                .map(|obj| obj.id);

            if let Some(obj_id) = commander_obj_id {
                state.replacement_effects.push(ReplacementEffect {
                    source: obj_id,
                    replacement: ReplacementType::CommanderZoneChoice {
                        commander_card_id,
                        owner: player.id,
                    },
                    duration: mtg_types::continuous::EffectDuration::Permanent,
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{new_game, GameConfig};
    use mtg_types::card::{Card, CardId, CardType};
    use mtg_types::color::ColorSet;
    use mtg_types::format::FormatRules;
    use mtg_types::mana::ManaCost;
    use mtg_types::object::{CounterType, GameObject};
    use std::collections::HashMap;

    fn test_game() -> GameState {
        let land = Card {
            id: CardId(1),
            name: "Land".to_string(),
            mana_cost: ManaCost::new(),
            supertypes: vec![],
            card_types: vec![CardType::Land],
            subtypes: vec![],
            oracle_text: String::new(),
            power: None,
            toughness: None,
            loyalty: None,
            color_identity: ColorSet::new(),
            keywords: vec![],
            abilities: vec![],
        };
        let mut registry = HashMap::new();
        registry.insert(CardId(1), land);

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
    fn test_no_replacement_proceeds() {
        let state = test_game();
        let result = check_zone_replacement(&state, GameObjectId(1), Zone::Graveyard);
        assert!(matches!(
            result,
            ZoneReplacementResult::Proceed(Zone::Graveyard)
        ));
    }

    #[test]
    fn test_etb_enters_tapped() {
        let mut state = test_game();
        let obj_id = state.new_object_id();
        let obj = GameObject::new(obj_id, CardId(1), PlayerId(0), Zone::Battlefield);
        state.objects.insert(obj_id, obj);
        state.battlefield.push(obj_id);

        // Add an enters-tapped replacement targeting this object
        state.replacement_effects.push(ReplacementEffect {
            source: obj_id,
            replacement: ReplacementType::EntersTapped {
                affected: ETBFilter::Source,
            },
            duration: mtg_types::continuous::EffectDuration::WhileSourceOnBattlefield,
        });

        apply_etb_modifications(&mut state, obj_id);
        assert!(state.objects.get(&obj_id).unwrap().tapped);
    }

    #[test]
    fn test_etb_enters_with_counters() {
        let mut state = test_game();
        let obj_id = state.new_object_id();
        let obj = GameObject::new(obj_id, CardId(1), PlayerId(0), Zone::Battlefield);
        state.objects.insert(obj_id, obj);
        state.battlefield.push(obj_id);

        state.replacement_effects.push(ReplacementEffect {
            source: obj_id,
            replacement: ReplacementType::EntersWithCounters {
                affected: ETBFilter::Source,
                counter_type: CounterType::PlusOnePlusOne,
                count: 4,
            },
            duration: mtg_types::continuous::EffectDuration::WhileSourceOnBattlefield,
        });

        apply_etb_modifications(&mut state, obj_id);
        assert_eq!(
            state
                .objects
                .get(&obj_id)
                .unwrap()
                .counter_count(CounterType::PlusOnePlusOne),
            4
        );
    }

    #[test]
    fn test_damage_prevention() {
        let state = test_game();
        // No prevention — damage passes through
        assert_eq!(
            check_damage_replacement(&state, GameObjectId(1), None, Some(PlayerId(0)), 3),
            3
        );
    }
}
