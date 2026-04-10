//! Scenario tests for the continuous effects layer system (rules 613).

use std::collections::HashMap;

use mtg_engine::effects::calculate_effective_stats;
use mtg_engine::game::{new_game, GameConfig};
use mtg_types::ability::KeywordAbility;
use mtg_types::card::{Card, CardId, CardType};
use mtg_types::color::ColorSet;
use mtg_types::continuous::*;
use mtg_types::format::FormatRules;
use mtg_types::mana::ManaCost;
use mtg_types::object::{CounterType, GameObject, GameObjectId};
use mtg_types::player::PlayerId;
use mtg_types::zone::Zone;

fn base_game() -> mtg_engine::game::GameState {
    let bear = Card {
        id: CardId(2),
        name: "Grizzly Bears".to_string(),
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
    };
    let flyer = Card {
        id: CardId(3),
        name: "Wind Drake".to_string(),
        mana_cost: ManaCost::parse("{2}{U}").unwrap(),
        supertypes: vec![],
        card_types: vec![CardType::Creature],
        subtypes: vec![],
        oracle_text: String::new(),
        power: Some(2),
        toughness: Some(2),
        loyalty: None,
        color_identity: ColorSet::new(),
        keywords: vec![KeywordAbility::Flying],
        abilities: vec![],
    };
    let filler = Card {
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

    let mut registry = HashMap::new();
    registry.insert(CardId(2), bear);
    registry.insert(CardId(3), flyer);
    registry.insert(CardId(999), filler);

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
    new_game(config, registry)
}

fn place_creature(
    state: &mut mtg_engine::game::GameState,
    card_id: CardId,
    controller: PlayerId,
) -> GameObjectId {
    let obj_id = state.new_object_id();
    let mut obj = GameObject::new(obj_id, card_id, controller, Zone::Battlefield);
    obj.summoning_sick = false;
    state.objects.insert(obj_id, obj);
    state.battlefield.push(obj_id);
    obj_id
}

/// Rule 613.4c: Layer 7c — pump gives +3/+3.
#[test]
fn test_rule_613_4c_pump_effect() {
    let mut state = base_game();
    let bear = place_creature(&mut state, CardId(2), PlayerId(0));

    state.continuous_effects.push(ContinuousEffect {
        source: GameObjectId(900),
        effect_type: ContinuousEffectType::ModifyPT {
            target: EffectTarget::Specific(bear),
            power: 3,
            toughness: 3,
        },
        timestamp: 1,
        duration: EffectDuration::EndOfTurn,
    });

    let stats = calculate_effective_stats(&state, bear).unwrap();
    assert_eq!(stats.power, 5);
    assert_eq!(stats.toughness, 5);
}

/// Rule 613.4d: Layer 7d — +1/+1 counters.
#[test]
fn test_rule_613_4d_counter_modification() {
    let mut state = base_game();
    let bear = place_creature(&mut state, CardId(2), PlayerId(0));
    state
        .objects
        .get_mut(&bear)
        .unwrap()
        .add_counters(CounterType::PlusOnePlusOne, 2);

    let stats = calculate_effective_stats(&state, bear).unwrap();
    assert_eq!(stats.power, 4);
    assert_eq!(stats.toughness, 4);
}

/// Rule 613.4b: Layer 7b — SetPT overrides.
#[test]
fn test_rule_613_4b_set_pt() {
    let mut state = base_game();
    let bear = place_creature(&mut state, CardId(2), PlayerId(0));

    state.continuous_effects.push(ContinuousEffect {
        source: GameObjectId(900),
        effect_type: ContinuousEffectType::SetPT {
            target: EffectTarget::Specific(bear),
            power: 0,
            toughness: 1,
        },
        timestamp: 1,
        duration: EffectDuration::WhileSourceOnBattlefield,
    });

    let stats = calculate_effective_stats(&state, bear).unwrap();
    assert_eq!(stats.power, 0);
    assert_eq!(stats.toughness, 1);
}

/// Rule 613: 7b (set) before 7c (modify) — Humility + Anthem = 1/2.
#[test]
fn test_rule_613_set_then_modify() {
    let mut state = base_game();
    let bear = place_creature(&mut state, CardId(2), PlayerId(0));

    state.continuous_effects.push(ContinuousEffect {
        source: GameObjectId(900),
        effect_type: ContinuousEffectType::SetPT {
            target: EffectTarget::Specific(bear),
            power: 0,
            toughness: 1,
        },
        timestamp: 1,
        duration: EffectDuration::WhileSourceOnBattlefield,
    });
    state.continuous_effects.push(ContinuousEffect {
        source: GameObjectId(901),
        effect_type: ContinuousEffectType::ModifyPT {
            target: EffectTarget::Specific(bear),
            power: 1,
            toughness: 1,
        },
        timestamp: 2,
        duration: EffectDuration::WhileSourceOnBattlefield,
    });

    let stats = calculate_effective_stats(&state, bear).unwrap();
    assert_eq!(stats.power, 1);
    assert_eq!(stats.toughness, 2);
}

/// Rule 613.3: Layer 6 — remove all abilities.
#[test]
fn test_rule_613_3_remove_all_abilities() {
    let mut state = base_game();
    let flyer = place_creature(&mut state, CardId(3), PlayerId(0));

    state.continuous_effects.push(ContinuousEffect {
        source: GameObjectId(900),
        effect_type: ContinuousEffectType::RemoveAllAbilities {
            target: EffectTarget::Specific(flyer),
        },
        timestamp: 1,
        duration: EffectDuration::WhileSourceOnBattlefield,
    });

    let stats = calculate_effective_stats(&state, flyer).unwrap();
    assert!(stats.keywords.is_empty());
}

/// Rule 613.2: Layer 2 — control change.
#[test]
fn test_rule_613_2_control_change() {
    let mut state = base_game();
    let bear = place_creature(&mut state, CardId(2), PlayerId(0));

    state.continuous_effects.push(ContinuousEffect {
        source: GameObjectId(900),
        effect_type: ContinuousEffectType::ChangeControl {
            target: bear,
            new_controller: PlayerId(1),
        },
        timestamp: 1,
        duration: EffectDuration::WhileSourceOnBattlefield,
    });

    let stats = calculate_effective_stats(&state, bear).unwrap();
    assert_eq!(stats.controller, PlayerId(1));
}

/// Full Humility + Anthem on a flyer: 1/2 no abilities.
#[test]
fn test_humility_plus_anthem_full() {
    let mut state = base_game();
    let flyer = place_creature(&mut state, CardId(3), PlayerId(0));

    // Humility: layer 6 + layer 7b
    state.continuous_effects.push(ContinuousEffect {
        source: GameObjectId(900),
        effect_type: ContinuousEffectType::RemoveAllAbilities {
            target: EffectTarget::Specific(flyer),
        },
        timestamp: 1,
        duration: EffectDuration::WhileSourceOnBattlefield,
    });
    state.continuous_effects.push(ContinuousEffect {
        source: GameObjectId(900),
        effect_type: ContinuousEffectType::SetPT {
            target: EffectTarget::Specific(flyer),
            power: 0,
            toughness: 1,
        },
        timestamp: 2,
        duration: EffectDuration::WhileSourceOnBattlefield,
    });
    // Anthem: layer 7c
    state.continuous_effects.push(ContinuousEffect {
        source: GameObjectId(901),
        effect_type: ContinuousEffectType::ModifyPT {
            target: EffectTarget::Specific(flyer),
            power: 1,
            toughness: 1,
        },
        timestamp: 3,
        duration: EffectDuration::WhileSourceOnBattlefield,
    });

    let stats = calculate_effective_stats(&state, flyer).unwrap();
    assert_eq!(stats.power, 1);
    assert_eq!(stats.toughness, 2);
    assert!(!stats.keywords.contains(&KeywordAbility::Flying));
}

/// End-of-turn cleanup removes temporary effects.
#[test]
fn test_end_of_turn_cleanup() {
    let mut state = base_game();
    let bear = place_creature(&mut state, CardId(2), PlayerId(0));

    state.continuous_effects.push(ContinuousEffect {
        source: GameObjectId(900),
        effect_type: ContinuousEffectType::ModifyPT {
            target: EffectTarget::Specific(bear),
            power: 3,
            toughness: 3,
        },
        timestamp: 1,
        duration: EffectDuration::EndOfTurn,
    });

    let stats = calculate_effective_stats(&state, bear).unwrap();
    assert_eq!(stats.power, 5);

    mtg_engine::effects::cleanup_end_of_turn_effects(&mut state);

    let stats = calculate_effective_stats(&state, bear).unwrap();
    assert_eq!(stats.power, 2);
}
