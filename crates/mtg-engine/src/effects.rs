use mtg_types::ability::{AbilityDef, CardFilter, ControllerFilter, KeywordAbility};
use mtg_types::continuous::{
    ContinuousEffect, ContinuousEffectType, EffectDuration, EffectTarget, EffectiveStats,
};
use mtg_types::effect::{Effect, TargetRef};
use mtg_types::object::{CounterType, GameObjectId};
use mtg_types::player::PlayerId;

use crate::game::GameState;

/// Calculate the effective stats for an object by applying all relevant continuous effects
/// in layer order (layer 2, 6, 7b/SetPT=72, 7c/ModifyPT=73, then 7d counters).
pub fn calculate_effective_stats(
    state: &GameState,
    obj_id: GameObjectId,
) -> Option<EffectiveStats> {
    let obj = state.objects.get(&obj_id)?;
    let card = state.card_registry.get(&obj.card_id)?;

    // Base stats from card
    let base_power = card.power.unwrap_or(0);
    let base_toughness = card.toughness.unwrap_or(0);
    let base_controller = obj.controller;
    let base_keywords: Vec<KeywordAbility> = card.keywords.clone();

    let mut power = base_power;
    let mut toughness = base_toughness;
    let mut controller = base_controller;
    let mut keywords = base_keywords;

    // Collect applicable effects and sort by (layer, timestamp)
    let mut applicable: Vec<&ContinuousEffect> = state
        .continuous_effects
        .iter()
        .filter(|e| effect_targets_object(state, &e.effect_type, obj_id, controller))
        .collect();

    applicable.sort_by_key(|e| (e.effect_type.layer(), e.timestamp));

    // Apply each effect in layer order
    for effect in &applicable {
        match &effect.effect_type {
            ContinuousEffectType::ChangeControl { new_controller, .. } => {
                controller = *new_controller;
            }
            ContinuousEffectType::GrantAbility { ability, .. } => {
                if !keywords.contains(ability) {
                    keywords.push(*ability);
                }
            }
            ContinuousEffectType::RemoveAbility { ability, .. } => {
                keywords.retain(|k| k != ability);
            }
            ContinuousEffectType::RemoveAllAbilities { .. } => {
                keywords.clear();
            }
            ContinuousEffectType::SetPT {
                power: p,
                toughness: t,
                ..
            } => {
                power = *p;
                toughness = *t;
            }
            ContinuousEffectType::ModifyPT {
                power: p,
                toughness: t,
                ..
            } => {
                power += p;
                toughness += t;
            }
        }
    }

    // Layer 7d: +1/+1 and -1/-1 counter bonuses
    if let Some(obj) = state.objects.get(&obj_id) {
        let plus = obj.counter_count(CounterType::PlusOnePlusOne) as i32;
        let minus = obj.counter_count(CounterType::MinusOneMinusOne) as i32;
        power += plus - minus;
        toughness += plus - minus;
    }

    Some(EffectiveStats {
        power,
        toughness,
        controller,
        keywords,
    })
}

/// Check if a continuous effect targets the given object.
pub fn effect_targets_object(
    state: &GameState,
    effect_type: &ContinuousEffectType,
    obj_id: GameObjectId,
    controller: PlayerId,
) -> bool {
    match effect_type {
        ContinuousEffectType::ChangeControl { target, .. } => *target == obj_id,
        ContinuousEffectType::GrantAbility { target, .. }
        | ContinuousEffectType::RemoveAbility { target, .. }
        | ContinuousEffectType::RemoveAllAbilities { target }
        | ContinuousEffectType::SetPT { target, .. }
        | ContinuousEffectType::ModifyPT { target, .. } => match target {
            EffectTarget::Specific(id) => *id == obj_id,
            EffectTarget::AllMatching(filter) => {
                object_matches_filter(state, obj_id, controller, filter)
            }
        },
    }
}

/// Check if an object matches a CardFilter.
pub fn object_matches_filter(
    state: &GameState,
    obj_id: GameObjectId,
    controller: PlayerId,
    filter: &CardFilter,
) -> bool {
    let Some(obj) = state.objects.get(&obj_id) else {
        return false;
    };
    let Some(card) = state.card_registry.get(&obj.card_id) else {
        return false;
    };

    if let Some(card_type) = filter.card_type {
        if !card.card_types.contains(&card_type) {
            return false;
        }
    }

    if let Some(color) = filter.color {
        if !card.color_identity.contains(color) {
            return false;
        }
    }

    if let Some(ctrl_filter) = filter.controller {
        match ctrl_filter {
            ControllerFilter::You => {
                if obj.controller != controller {
                    return false;
                }
            }
            ControllerFilter::Opponent => {
                if obj.controller == controller {
                    return false;
                }
            }
            ControllerFilter::Any => {}
        }
    }

    if let Some(min_power) = filter.min_power {
        let obj_power = card.power.unwrap_or(0);
        if obj_power < min_power {
            return false;
        }
    }

    if let Some(max_cmc) = filter.max_cmc {
        let cmc = card.mana_cost.cmc();
        if cmc > max_cmc {
            return false;
        }
    }

    true
}

/// Scan a card's static abilities and register them as ContinuousEffects.
/// Currently handles `Effect::Pump` with `TargetRef::Each(filter)` → ModifyPT AllMatching
/// and `Effect::Pump` with `TargetRef::Source` → ModifyPT Specific.
pub fn register_static_effects(state: &mut GameState, obj_id: GameObjectId) {
    let card_id = match state.objects.get(&obj_id) {
        Some(o) => o.card_id,
        None => return,
    };

    let card = match state.card_registry.get(&card_id) {
        Some(c) => c.clone(),
        None => return,
    };

    let source_obj_controller = state.objects.get(&obj_id).map(|o| o.controller);

    for ability in &card.abilities {
        if let AbilityDef::Static(static_ability) = ability {
            if let Some(effect) = convert_static_effect_to_continuous(
                state,
                obj_id,
                &static_ability.effect,
                source_obj_controller,
            ) {
                let ts = state.next_timestamp();
                state.continuous_effects.push(ContinuousEffect {
                    source: obj_id,
                    effect_type: effect,
                    timestamp: ts,
                    duration: EffectDuration::WhileSourceOnBattlefield,
                });
            }
        }
    }
}

fn convert_static_effect_to_continuous(
    _state: &GameState,
    obj_id: GameObjectId,
    effect: &Effect,
    _controller: Option<PlayerId>,
) -> Option<ContinuousEffectType> {
    match effect {
        Effect::Pump {
            target,
            power,
            toughness,
            ..
        } => match target {
            TargetRef::Each(filter) => Some(ContinuousEffectType::ModifyPT {
                target: EffectTarget::AllMatching(filter.clone()),
                power: *power,
                toughness: *toughness,
            }),
            TargetRef::Source => Some(ContinuousEffectType::ModifyPT {
                target: EffectTarget::Specific(obj_id),
                power: *power,
                toughness: *toughness,
            }),
            _ => None,
        },
        _ => None,
    }
}

/// Remove all continuous effects whose source is the given object.
pub fn remove_effects_from_source(state: &mut GameState, source: GameObjectId) {
    state.continuous_effects.retain(|e| e.source != source);
}

/// Remove all end-of-turn continuous effects.
pub fn cleanup_end_of_turn_effects(state: &mut GameState) {
    state
        .continuous_effects
        .retain(|e| e.duration != EffectDuration::EndOfTurn);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{new_game, GameConfig};
    use mtg_types::ability::StaticAbility;
    use mtg_types::card::{Card, CardId, CardType};
    use mtg_types::color::ColorSet;
    use mtg_types::continuous::EffectDuration;
    use mtg_types::effect::Duration;
    use mtg_types::format::FormatRules;
    use mtg_types::mana::ManaCost;
    use mtg_types::object::GameObject;
    use std::collections::HashMap;

    fn make_bear_card(id: u64) -> Card {
        Card {
            id: CardId(id),
            name: format!("Bear{id}"),
            mana_cost: ManaCost::parse("{1}{G}").unwrap(),
            supertypes: vec![],
            card_types: vec![CardType::Creature],
            subtypes: vec![],
            oracle_text: String::new(),
            power: Some(2),
            toughness: Some(2),
            loyalty: None,
            color_identity: ColorSet::new(),
            keywords: vec![],
            abilities: vec![],
        }
    }

    fn base_state(cards: Vec<Card>) -> (GameState, Vec<GameObjectId>) {
        let mut registry = HashMap::new();
        let mut card_ids = vec![];
        for card in &cards {
            registry.insert(card.id, card.clone());
            card_ids.push(card.id);
        }
        // filler land card
        let land = Card {
            id: CardId(999),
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
        registry.insert(CardId(999), land);
        let deck = vec![CardId(999); 10];
        let config = GameConfig {
            format_rules: FormatRules::standard(),
            players: vec![
                ("Alice".to_string(), deck.clone()),
                ("Bob".to_string(), deck),
            ],
            commanders: vec![None, None],
            seed: 42,
        };
        let mut state = new_game(config, registry);

        let mut obj_ids = vec![];
        for card_id in card_ids {
            let obj_id = state.new_object_id();
            let obj = GameObject::new(
                obj_id,
                card_id,
                PlayerId(0),
                mtg_types::zone::Zone::Battlefield,
            );
            state.objects.insert(obj_id, obj);
            state.battlefield.push(obj_id);
            obj_ids.push(obj_id);
        }
        (state, obj_ids)
    }

    #[test]
    fn test_base_stats() {
        let (state, obj_ids) = base_state(vec![make_bear_card(1)]);
        let stats = calculate_effective_stats(&state, obj_ids[0]).unwrap();
        assert_eq!(stats.power, 2);
        assert_eq!(stats.toughness, 2);
        assert_eq!(stats.controller, PlayerId(0));
        assert!(stats.keywords.is_empty());
    }

    #[test]
    fn test_layer_7c_modify_pt() {
        let (mut state, obj_ids) = base_state(vec![make_bear_card(1)]);
        let obj_id = obj_ids[0];
        let ts = state.next_timestamp();
        state.continuous_effects.push(ContinuousEffect {
            source: obj_id,
            effect_type: ContinuousEffectType::ModifyPT {
                target: EffectTarget::Specific(obj_id),
                power: 2,
                toughness: 1,
            },
            timestamp: ts,
            duration: EffectDuration::EndOfTurn,
        });

        let stats = calculate_effective_stats(&state, obj_id).unwrap();
        assert_eq!(stats.power, 4); // 2 base + 2 modify
        assert_eq!(stats.toughness, 3); // 2 base + 1 modify
    }

    #[test]
    fn test_layer_7d_counters() {
        let (mut state, obj_ids) = base_state(vec![make_bear_card(1)]);
        let obj_id = obj_ids[0];
        state
            .objects
            .get_mut(&obj_id)
            .unwrap()
            .add_counters(CounterType::PlusOnePlusOne, 2);

        let stats = calculate_effective_stats(&state, obj_id).unwrap();
        assert_eq!(stats.power, 4); // 2 base + 2 counters
        assert_eq!(stats.toughness, 4);
    }

    #[test]
    fn test_7c_and_7d_combined() {
        let (mut state, obj_ids) = base_state(vec![make_bear_card(1)]);
        let obj_id = obj_ids[0];

        // +1/+1 counter
        state
            .objects
            .get_mut(&obj_id)
            .unwrap()
            .add_counters(CounterType::PlusOnePlusOne, 1);

        // +2/+0 pump
        let ts = state.next_timestamp();
        state.continuous_effects.push(ContinuousEffect {
            source: obj_id,
            effect_type: ContinuousEffectType::ModifyPT {
                target: EffectTarget::Specific(obj_id),
                power: 2,
                toughness: 0,
            },
            timestamp: ts,
            duration: EffectDuration::EndOfTurn,
        });

        let stats = calculate_effective_stats(&state, obj_id).unwrap();
        assert_eq!(stats.power, 5); // 2 + 2 (pump) + 1 (counter)
        assert_eq!(stats.toughness, 3); // 2 + 0 (pump) + 1 (counter)
    }

    #[test]
    fn test_layer_7b_set_pt() {
        let (mut state, obj_ids) = base_state(vec![make_bear_card(1)]);
        let obj_id = obj_ids[0];
        let ts = state.next_timestamp();
        state.continuous_effects.push(ContinuousEffect {
            source: obj_id,
            effect_type: ContinuousEffectType::SetPT {
                target: EffectTarget::Specific(obj_id),
                power: 0,
                toughness: 1,
            },
            timestamp: ts,
            duration: EffectDuration::EndOfTurn,
        });

        let stats = calculate_effective_stats(&state, obj_id).unwrap();
        assert_eq!(stats.power, 0);
        assert_eq!(stats.toughness, 1);
    }

    #[test]
    fn test_humility_anthem_7b_then_7c() {
        // 7b SetPT → 0/1, then 7c ModifyPT → +1/+1: result should be 1/2
        let (mut state, obj_ids) = base_state(vec![make_bear_card(1)]);
        let obj_id = obj_ids[0];

        // Humility effect: SetPT (7b layer=72), lower timestamp
        let ts1 = state.next_timestamp();
        state.continuous_effects.push(ContinuousEffect {
            source: obj_id,
            effect_type: ContinuousEffectType::SetPT {
                target: EffectTarget::Specific(obj_id),
                power: 0,
                toughness: 1,
            },
            timestamp: ts1,
            duration: EffectDuration::Permanent,
        });

        // Anthem effect: ModifyPT (7c layer=73), higher timestamp
        let ts2 = state.next_timestamp();
        state.continuous_effects.push(ContinuousEffect {
            source: obj_id,
            effect_type: ContinuousEffectType::ModifyPT {
                target: EffectTarget::Specific(obj_id),
                power: 1,
                toughness: 1,
            },
            timestamp: ts2,
            duration: EffectDuration::Permanent,
        });

        let stats = calculate_effective_stats(&state, obj_id).unwrap();
        assert_eq!(stats.power, 1); // 0 (set) + 1 (modify)
        assert_eq!(stats.toughness, 2); // 1 (set) + 1 (modify)
    }

    #[test]
    fn test_layer_2_control() {
        let (mut state, obj_ids) = base_state(vec![make_bear_card(1)]);
        let obj_id = obj_ids[0];
        let ts = state.next_timestamp();
        state.continuous_effects.push(ContinuousEffect {
            source: obj_id,
            effect_type: ContinuousEffectType::ChangeControl {
                target: obj_id,
                new_controller: PlayerId(1),
            },
            timestamp: ts,
            duration: EffectDuration::EndOfTurn,
        });

        let stats = calculate_effective_stats(&state, obj_id).unwrap();
        assert_eq!(stats.controller, PlayerId(1));
    }

    #[test]
    fn test_layer_6_grant_ability() {
        let (mut state, obj_ids) = base_state(vec![make_bear_card(1)]);
        let obj_id = obj_ids[0];
        let ts = state.next_timestamp();
        state.continuous_effects.push(ContinuousEffect {
            source: obj_id,
            effect_type: ContinuousEffectType::GrantAbility {
                target: EffectTarget::Specific(obj_id),
                ability: KeywordAbility::Flying,
            },
            timestamp: ts,
            duration: EffectDuration::EndOfTurn,
        });

        let stats = calculate_effective_stats(&state, obj_id).unwrap();
        assert!(stats.keywords.contains(&KeywordAbility::Flying));
    }

    #[test]
    fn test_cleanup_end_of_turn_effects() {
        let (mut state, obj_ids) = base_state(vec![make_bear_card(1)]);
        let obj_id = obj_ids[0];

        let ts1 = state.next_timestamp();
        state.continuous_effects.push(ContinuousEffect {
            source: obj_id,
            effect_type: ContinuousEffectType::ModifyPT {
                target: EffectTarget::Specific(obj_id),
                power: 2,
                toughness: 2,
            },
            timestamp: ts1,
            duration: EffectDuration::EndOfTurn,
        });

        let ts2 = state.next_timestamp();
        state.continuous_effects.push(ContinuousEffect {
            source: obj_id,
            effect_type: ContinuousEffectType::ModifyPT {
                target: EffectTarget::Specific(obj_id),
                power: 1,
                toughness: 1,
            },
            timestamp: ts2,
            duration: EffectDuration::Permanent,
        });

        assert_eq!(state.continuous_effects.len(), 2);
        cleanup_end_of_turn_effects(&mut state);
        assert_eq!(state.continuous_effects.len(), 1);
        assert_eq!(
            state.continuous_effects[0].duration,
            EffectDuration::Permanent
        );
    }

    #[test]
    fn test_remove_effects_from_source() {
        let (mut state, obj_ids) = base_state(vec![make_bear_card(1), make_bear_card(2)]);
        let obj_a = obj_ids[0];
        let obj_b = obj_ids[1];

        let ts1 = state.next_timestamp();
        state.continuous_effects.push(ContinuousEffect {
            source: obj_a,
            effect_type: ContinuousEffectType::ModifyPT {
                target: EffectTarget::Specific(obj_a),
                power: 1,
                toughness: 1,
            },
            timestamp: ts1,
            duration: EffectDuration::WhileSourceOnBattlefield,
        });

        let ts2 = state.next_timestamp();
        state.continuous_effects.push(ContinuousEffect {
            source: obj_b,
            effect_type: ContinuousEffectType::ModifyPT {
                target: EffectTarget::Specific(obj_b),
                power: 1,
                toughness: 1,
            },
            timestamp: ts2,
            duration: EffectDuration::WhileSourceOnBattlefield,
        });

        assert_eq!(state.continuous_effects.len(), 2);
        remove_effects_from_source(&mut state, obj_a);
        assert_eq!(state.continuous_effects.len(), 1);
        assert_eq!(state.continuous_effects[0].source, obj_b);
    }

    #[test]
    fn test_register_static_effects() {
        let anthem = Card {
            id: CardId(10),
            name: "Glorious Anthem".to_string(),
            mana_cost: ManaCost::parse("{1}{W}{W}").unwrap(),
            supertypes: vec![],
            card_types: vec![CardType::Enchantment],
            subtypes: vec![],
            oracle_text: "Creatures you control get +1/+1.".to_string(),
            power: None,
            toughness: None,
            loyalty: None,
            color_identity: ColorSet::new(),
            keywords: vec![],
            abilities: vec![AbilityDef::Static(StaticAbility {
                effect: Effect::Pump {
                    target: TargetRef::Each(CardFilter {
                        card_type: Some(CardType::Creature),
                        color: None,
                        controller: Some(ControllerFilter::You),
                        min_power: None,
                        max_cmc: None,
                    }),
                    power: 1,
                    toughness: 1,
                    duration: Duration::Permanent,
                },
                condition: None,
            })],
        };

        let (mut state, obj_ids) = base_state(vec![anthem]);
        let anthem_id = obj_ids[0];

        assert_eq!(state.continuous_effects.len(), 0);
        register_static_effects(&mut state, anthem_id);
        assert_eq!(state.continuous_effects.len(), 1);

        let effect = &state.continuous_effects[0];
        assert_eq!(effect.source, anthem_id);
        assert_eq!(effect.duration, EffectDuration::WhileSourceOnBattlefield);
        assert!(matches!(
            effect.effect_type,
            ContinuousEffectType::ModifyPT {
                power: 1,
                toughness: 1,
                ..
            }
        ));
    }
}
