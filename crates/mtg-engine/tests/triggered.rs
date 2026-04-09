//! Scenario tests for triggered abilities (rules 603).

use std::collections::HashMap;

use mtg_engine::game::{new_game, GameConfig};
use mtg_engine::triggers::check_triggers;
use mtg_types::ability::{AbilityDef, CardFilter, TriggerCondition, TriggeredAbility};
use mtg_types::card::{Card, CardId, CardType};
use mtg_types::color::ColorSet;
use mtg_types::effect::{Effect, PlayerRef};
use mtg_types::event::GameEvent;
use mtg_types::format::FormatRules;
use mtg_types::mana::ManaCost;
use mtg_types::object::{GameObject, GameObjectId};
use mtg_types::player::PlayerId;
use mtg_types::zone::Zone;

fn game_with_etb_creature() -> (mtg_engine::game::GameState, GameObjectId) {
    let etb_creature = Card {
        id: CardId(50),
        name: "Elvish Visionary".to_string(),
        mana_cost: ManaCost::parse("{1}{G}").unwrap(),
        supertypes: vec![],
        card_types: vec![CardType::Creature],
        subtypes: vec![],
        oracle_text: "When ~ ETB, draw a card.".to_string(),
        power: Some(1),
        toughness: Some(1),
        loyalty: None,
        color_identity: ColorSet::new(),
        keywords: vec![],
        abilities: vec![AbilityDef::Triggered(TriggeredAbility {
            trigger: TriggerCondition::EntersBattlefield(CardFilter {
                card_type: None,
                color: None,
                controller: None,
                min_power: None,
                max_cmc: None,
            }),
            effect: Effect::DrawCards {
                player: PlayerRef::Controller,
                count: 1,
            },
            target: None,
        })],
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
    registry.insert(CardId(50), etb_creature);
    registry.insert(CardId(999), filler);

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
    let mut state = new_game(config, registry);

    let obj_id = state.new_object_id();
    let obj = GameObject::new(obj_id, CardId(50), PlayerId(0), Zone::Battlefield);
    state.objects.insert(obj_id, obj);
    state.battlefield.push(obj_id);

    state
        .pending_events
        .push(GameEvent::ObjectEnteredBattlefield {
            object_id: obj_id,
            controller: PlayerId(0),
        });

    (state, obj_id)
}

/// Rule 603.6a: ETB triggers fire when a permanent enters the battlefield.
#[test]
fn test_rule_603_6a_etb_trigger_fires() {
    let (state, _) = game_with_etb_creature();
    let triggers = check_triggers(&state);
    assert!(!triggers.is_empty(), "ETB trigger should fire");
    assert_eq!(triggers[0].controller, PlayerId(0));
}

/// Rule 603.3b: APNAP ordering — active player's triggers go on stack first (bottom).
#[test]
fn test_rule_603_3b_apnap_ordering() {
    let (mut state, _) = game_with_etb_creature();
    let triggers = check_triggers(&state);
    state.pending_events.clear();
    mtg_engine::triggers::apnap_order_triggers(&mut state, triggers);
    assert_eq!(state.stack.len(), 1);
    assert_eq!(state.stack[0].controller, PlayerId(0));
}
