//! Scenario tests for replacement effects (rule 614).

use std::collections::HashMap;

use mtg_engine::effects::calculate_effective_stats;
use mtg_engine::game::{new_game, GameConfig, GameState};
use mtg_engine::replacement::apply_etb_modifications;
use mtg_types::card::{Card, CardId, CardType};
use mtg_types::color::ColorSet;
use mtg_types::format::FormatRules;
use mtg_types::mana::ManaCost;
use mtg_types::object::{CounterType, GameObject};
use mtg_types::player::PlayerId;
use mtg_types::zone::Zone;

fn base_game_with_cards(cards: Vec<Card>) -> GameState {
    let filler = Card {
        id: CardId(999),
        name: "Filler".to_string(),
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
    registry.insert(CardId(999), filler);
    for card in &cards {
        registry.insert(card.id, card.clone());
    }

    let deck = vec![CardId(999); 20];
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

/// Rule 614.1c: Bojuka Bog enters the battlefield tapped.
#[test]
fn test_rule_614_1c_enters_tapped() {
    let bog = Card {
        id: CardId(70),
        name: "Bojuka Bog".to_string(),
        mana_cost: ManaCost::new(),
        supertypes: vec![],
        card_types: vec![CardType::Land],
        subtypes: vec![],
        oracle_text: "Enters tapped.".to_string(),
        power: None,
        toughness: None,
        loyalty: None,
        color_identity: ColorSet::new(),
        keywords: vec![],
        abilities: vec![mtg_types::ability::AbilityDef::Static(
            mtg_types::ability::StaticAbility {
                effect: mtg_types::effect::Effect::Tap {
                    target: mtg_types::effect::TargetRef::Source,
                },
                condition: None,
            },
        )],
    };

    let mut state = base_game_with_cards(vec![bog]);

    // Place Bojuka Bog on battlefield
    let obj_id = state.new_object_id();
    let obj = GameObject::new(obj_id, CardId(70), PlayerId(0), Zone::Battlefield);
    state.objects.insert(obj_id, obj);
    state.battlefield.push(obj_id);

    // Apply ETB modifications
    apply_etb_modifications(&mut state, obj_id);

    assert!(
        state.objects.get(&obj_id).unwrap().tapped,
        "Bojuka Bog should enter tapped"
    );
}

/// Rule 614.1c: Clockwork Beast enters with four +1/+1 counters.
#[test]
fn test_rule_614_1c_enters_with_counters() {
    let beast = Card {
        id: CardId(72),
        name: "Clockwork Beast".to_string(),
        mana_cost: ManaCost::parse("{4}").unwrap(),
        supertypes: vec![],
        card_types: vec![CardType::Creature],
        subtypes: vec![],
        oracle_text: "Enters with 4 +1/+1 counters.".to_string(),
        power: Some(0),
        toughness: Some(0),
        loyalty: None,
        color_identity: ColorSet::new(),
        keywords: vec![],
        abilities: vec![mtg_types::ability::AbilityDef::Static(
            mtg_types::ability::StaticAbility {
                effect: mtg_types::effect::Effect::PutCounters {
                    target: mtg_types::effect::TargetRef::Source,
                    counter_type: CounterType::PlusOnePlusOne,
                    count: 4,
                },
                condition: None,
            },
        )],
    };

    let mut state = base_game_with_cards(vec![beast]);

    let obj_id = state.new_object_id();
    let obj = GameObject::new(obj_id, CardId(72), PlayerId(0), Zone::Battlefield);
    state.objects.insert(obj_id, obj);
    state.battlefield.push(obj_id);

    apply_etb_modifications(&mut state, obj_id);

    let obj = state.objects.get(&obj_id).unwrap();
    assert_eq!(
        obj.counter_count(CounterType::PlusOnePlusOne),
        4,
        "Clockwork Beast should have 4 +1/+1 counters"
    );

    // Verify effective stats show 4/4 (0/0 base + 4 counters)
    let stats = calculate_effective_stats(&state, obj_id).unwrap();
    assert_eq!(stats.power, 4);
    assert_eq!(stats.toughness, 4);
}

/// Normal permanent enters untapped with no modifications.
#[test]
fn test_no_replacement_enters_normally() {
    let bear = Card {
        id: CardId(10),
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

    let mut state = base_game_with_cards(vec![bear]);

    let obj_id = state.new_object_id();
    let obj = GameObject::new(obj_id, CardId(10), PlayerId(0), Zone::Battlefield);
    state.objects.insert(obj_id, obj);
    state.battlefield.push(obj_id);

    apply_etb_modifications(&mut state, obj_id);

    let obj = state.objects.get(&obj_id).unwrap();
    assert!(!obj.tapped, "Normal creature should not enter tapped");
    assert_eq!(obj.counter_count(CounterType::PlusOnePlusOne), 0);
}
