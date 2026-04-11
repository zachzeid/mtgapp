//! Scenario tests for MTG combat (rules 506-511).

use std::collections::HashMap;

use mtg_engine::combat::*;
use mtg_engine::game::{new_game, GameConfig};
use mtg_types::ability::KeywordAbility;
use mtg_types::action::AttackTarget;
use mtg_types::card::{Card, CardId, CardType};
use mtg_types::color::ColorSet;
use mtg_types::format::FormatRules;
use mtg_types::mana::ManaCost;
use mtg_types::object::{GameObject, GameObjectId};
use mtg_types::player::PlayerId;
use mtg_types::zone::Zone;

fn game_with_battlefield(
    attacker_keywords: Vec<KeywordAbility>,
    blocker_keywords: Vec<KeywordAbility>,
) -> (mtg_engine::game::GameState, GameObjectId, GameObjectId) {
    let attacker_card = Card {
        id: CardId(100),
        name: "Attacker".to_string(),
        mana_cost: ManaCost::parse("{1}{G}").unwrap(),
        supertypes: vec![],
        card_types: vec![CardType::Creature],
        subtypes: vec![],
        oracle_text: String::new(),
        power: Some(3),
        toughness: Some(3),
        loyalty: None,
        color_identity: ColorSet::new(),
        keywords: attacker_keywords,
        abilities: vec![],
    };
    let blocker_card = Card {
        id: CardId(101),
        name: "Blocker".to_string(),
        mana_cost: ManaCost::parse("{1}{W}").unwrap(),
        supertypes: vec![],
        card_types: vec![CardType::Creature],
        subtypes: vec![],
        oracle_text: String::new(),
        power: Some(2),
        toughness: Some(4),
        loyalty: None,
        color_identity: ColorSet::new(),
        keywords: blocker_keywords,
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
    registry.insert(CardId(100), attacker_card);
    registry.insert(CardId(101), blocker_card);
    registry.insert(CardId(999), filler);

    let deck = vec![CardId(999); 10];
    let config = GameConfig {
        format_rules: FormatRules::standard(),
        players: vec![
            ("Attacker".to_string(), deck.clone()),
            ("Defender".to_string(), deck),
        ],
        commanders: vec![None, None],
        seed: 42,
    };
    let mut state = new_game(config, registry);

    let atk_id = state.new_object_id();
    let mut atk_obj = GameObject::new(atk_id, CardId(100), PlayerId(0), Zone::Battlefield);
    atk_obj.summoning_sick = false;
    state.objects.insert(atk_id, atk_obj);
    state.battlefield.push(atk_id);

    let blk_id = state.new_object_id();
    let mut blk_obj = GameObject::new(blk_id, CardId(101), PlayerId(1), Zone::Battlefield);
    blk_obj.summoning_sick = false;
    state.objects.insert(blk_id, blk_obj);
    state.battlefield.push(blk_id);

    (state, atk_id, blk_id)
}

/// Rule 702.19c: Trample — excess combat damage is dealt to the defending player.
#[test]
fn test_rule_702_19c_trample_excess_damage() {
    let (state, atk_id, blk_id) = game_with_battlefield(vec![KeywordAbility::Trample], vec![]);

    let combat = CombatState {
        attackers: vec![(atk_id, AttackTarget::Player(PlayerId(1)))],
        blockers: vec![(blk_id, atk_id)],
        blocker_order: Default::default(),
        blockers_declared: false,
    };

    let assignments = calculate_combat_damage(&state, &combat);
    let player_damage: u32 = assignments
        .iter()
        .filter(|a| matches!(a.target, DamageTarget::Player(_)))
        .map(|a| a.amount)
        .sum();
    // 3 power vs 4 toughness blocker — no trample gets through
    assert_eq!(player_damage, 0);
}

/// Rule 702.2b: Deathtouch — any nonzero amount of damage is considered lethal.
#[test]
fn test_rule_702_2b_deathtouch_one_damage_lethal() {
    let (state, atk_id, blk_id) = game_with_battlefield(
        vec![KeywordAbility::Deathtouch, KeywordAbility::Trample],
        vec![],
    );

    let combat = CombatState {
        attackers: vec![(atk_id, AttackTarget::Player(PlayerId(1)))],
        blockers: vec![(blk_id, atk_id)],
        blocker_order: Default::default(),
        blockers_declared: false,
    };

    let assignments = calculate_combat_damage(&state, &combat);
    let player_damage: u32 = assignments
        .iter()
        .filter(|a| matches!(a.target, DamageTarget::Player(_)))
        .map(|a| a.amount)
        .sum();
    // Deathtouch + trample: 1 to blocker, 2 tramples
    assert_eq!(player_damage, 2);
}

/// Rule 702.15: Lifelink — damage dealt causes controller to gain that much life.
#[test]
fn test_rule_702_15_lifelink_gains_life() {
    let (mut state, atk_id, _blk_id) =
        game_with_battlefield(vec![KeywordAbility::Lifelink], vec![]);

    let combat = CombatState {
        attackers: vec![(atk_id, AttackTarget::Player(PlayerId(1)))],
        blockers: vec![],
        blocker_order: Default::default(),
        blockers_declared: false,
    };

    let assignments = calculate_combat_damage(&state, &combat);
    let initial_life = state.players[0].life;
    apply_combat_damage(&mut state, &assignments);
    assert_eq!(state.players[0].life, initial_life + 3);
    assert_eq!(state.players[1].life, 17);
}

/// Rule 702.20: Vigilance — attacking doesn't cause the creature to tap.
#[test]
fn test_rule_702_20_vigilance_no_tap() {
    let (mut state, atk_id, _) = game_with_battlefield(vec![KeywordAbility::Vigilance], vec![]);

    let combat = CombatState {
        attackers: vec![(atk_id, AttackTarget::Player(PlayerId(1)))],
        blockers: vec![],
        blocker_order: Default::default(),
        blockers_declared: false,
    };

    tap_attackers(&mut state, &combat);
    assert!(!state.objects[&atk_id].tapped);
}
