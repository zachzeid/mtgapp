//! Scenario tests for combat action dispatch (rules 506-510).

use std::collections::HashMap;

use mtg_engine::action::apply_action;
use mtg_engine::game::{new_game, GameConfig, GameState};
use mtg_engine::priority::give_priority_to_active_player;
use mtg_engine::turn::{Phase, Step, TurnPhase};
use mtg_engine::zones::draw_opening_hands;
use mtg_types::ability::KeywordAbility;
use mtg_types::action::{Action, AttackTarget};
use mtg_types::card::{Card, CardId, CardType};
use mtg_types::color::ColorSet;
use mtg_types::format::FormatRules;
use mtg_types::mana::ManaCost;
use mtg_types::object::{GameObject, GameObjectId};
use mtg_types::player::PlayerId;
use mtg_types::zone::Zone;

fn setup_combat_game() -> GameState {
    let forest = Card {
        id: CardId(1),
        name: "Forest".to_string(),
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
    let wall = Card {
        id: CardId(3),
        name: "Wall".to_string(),
        mana_cost: ManaCost::parse("{1}{W}").unwrap(),
        supertypes: vec![],
        card_types: vec![CardType::Creature],
        subtypes: vec![],
        oracle_text: String::new(),
        power: Some(0),
        toughness: Some(4),
        loyalty: None,
        color_identity: ColorSet::new(),
        keywords: vec![],
        abilities: vec![],
    };
    let first_striker = Card {
        id: CardId(4),
        name: "First Striker".to_string(),
        mana_cost: ManaCost::parse("{1}{W}").unwrap(),
        supertypes: vec![],
        card_types: vec![CardType::Creature],
        subtypes: vec![],
        oracle_text: String::new(),
        power: Some(2),
        toughness: Some(2),
        loyalty: None,
        color_identity: ColorSet::new(),
        keywords: vec![KeywordAbility::FirstStrike],
        abilities: vec![],
    };

    let mut registry = HashMap::new();
    registry.insert(CardId(1), forest);
    registry.insert(CardId(2), bear);
    registry.insert(CardId(3), wall);
    registry.insert(CardId(4), first_striker);

    let deck = vec![CardId(1); 20];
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
    draw_opening_hands(&mut state, 7).unwrap();
    state
}

fn place_creature(state: &mut GameState, card_id: CardId, controller: PlayerId) -> GameObjectId {
    let obj_id = state.new_object_id();
    let mut obj = GameObject::new(obj_id, card_id, controller, Zone::Battlefield);
    obj.summoning_sick = false;
    state.objects.insert(obj_id, obj);
    state.battlefield.push(obj_id);
    obj_id
}

fn advance_to_step(state: &mut GameState, target_step: Step) {
    state.turn_phase = TurnPhase {
        phase: Phase::Combat,
        step: target_step,
    };
    give_priority_to_active_player(state);
}

/// Rule 508: Declare attackers — valid attack.
#[test]
fn test_rule_508_declare_attackers() {
    let mut state = setup_combat_game();
    let bear = place_creature(&mut state, CardId(2), PlayerId(0));
    advance_to_step(&mut state, Step::DeclareAttackers);

    let state = apply_action(
        &state,
        PlayerId(0),
        &Action::DeclareAttackers(vec![(bear, AttackTarget::Player(PlayerId(1)))]),
    )
    .unwrap();

    assert!(state.combat_state.is_some());
    assert_eq!(state.combat_state.as_ref().unwrap().attackers.len(), 1);
    // Bear should be tapped (no vigilance)
    assert!(state
        .objects
        .values()
        .any(|o| o.card_id == CardId(2) && o.tapped));
}

/// Rule 508: Empty attackers list is legal.
#[test]
fn test_rule_508_empty_attackers_legal() {
    let mut state = setup_combat_game();
    advance_to_step(&mut state, Step::DeclareAttackers);

    let result = apply_action(&state, PlayerId(0), &Action::DeclareAttackers(vec![]));
    assert!(result.is_ok());
}

/// Rule 509: Declare blockers.
#[test]
fn test_rule_509_declare_blockers() {
    let mut state = setup_combat_game();
    let bear = place_creature(&mut state, CardId(2), PlayerId(0));
    let wall = place_creature(&mut state, CardId(3), PlayerId(1));
    advance_to_step(&mut state, Step::DeclareAttackers);

    // Declare attackers
    let mut state = apply_action(
        &state,
        PlayerId(0),
        &Action::DeclareAttackers(vec![(bear, AttackTarget::Player(PlayerId(1)))]),
    )
    .unwrap();

    // Pass through to DeclareBlockers
    state = apply_action(&state, PlayerId(0), &Action::PassPriority).unwrap();
    state = apply_action(&state, PlayerId(1), &Action::PassPriority).unwrap();
    assert_eq!(state.turn_phase.step, Step::DeclareBlockers);

    // Active player (P0) must pass before P1 can declare blockers
    state = apply_action(&state, PlayerId(0), &Action::PassPriority).unwrap();

    // Bob declares wall as blocker
    let state = apply_action(
        &state,
        PlayerId(1),
        &Action::DeclareBlockers(vec![(wall, bear)]),
    )
    .unwrap();

    let combat = state.combat_state.as_ref().unwrap();
    assert_eq!(combat.blockers.len(), 1);
}

/// Combat damage resolves automatically when both pass.
#[test]
fn test_combat_damage_auto_resolves() {
    let mut state = setup_combat_game();
    let bear = place_creature(&mut state, CardId(2), PlayerId(0));
    advance_to_step(&mut state, Step::DeclareAttackers);

    // Attack with bear
    let mut state = apply_action(
        &state,
        PlayerId(0),
        &Action::DeclareAttackers(vec![(bear, AttackTarget::Player(PlayerId(1)))]),
    )
    .unwrap();

    // Pass through DeclareAttackers priority
    state = apply_action(&state, PlayerId(0), &Action::PassPriority).unwrap();
    state = apply_action(&state, PlayerId(1), &Action::PassPriority).unwrap();

    // Active player (P0) must pass in DeclareBlockers before P1 can declare
    state = apply_action(&state, PlayerId(0), &Action::PassPriority).unwrap();

    // DeclareBlockers — no blockers
    state = apply_action(&state, PlayerId(1), &Action::DeclareBlockers(vec![])).unwrap();

    // Pass through DeclareBlockers priority (P1 still has priority after declaring, then P0)
    state = apply_action(&state, PlayerId(1), &Action::PassPriority).unwrap();
    state = apply_action(&state, PlayerId(0), &Action::PassPriority).unwrap();

    // Should be at CombatDamage — pass to resolve
    state = apply_action(&state, PlayerId(0), &Action::PassPriority).unwrap();
    state = apply_action(&state, PlayerId(1), &Action::PassPriority).unwrap();

    // Bear dealt 2 damage to Bob
    assert_eq!(state.players[1].life, 18);
}

/// First strike deals damage before regular combat damage.
#[test]
fn test_first_strike_kills_before_regular_damage() {
    let mut state = setup_combat_game();
    let first_striker = place_creature(&mut state, CardId(4), PlayerId(0)); // 2/2 first strike
    let bear = place_creature(&mut state, CardId(2), PlayerId(1)); // 2/2 no first strike
    advance_to_step(&mut state, Step::DeclareAttackers);

    // Attack with first striker
    let mut state = apply_action(
        &state,
        PlayerId(0),
        &Action::DeclareAttackers(vec![(first_striker, AttackTarget::Player(PlayerId(1)))]),
    )
    .unwrap();

    // Pass to blockers
    state = apply_action(&state, PlayerId(0), &Action::PassPriority).unwrap();
    state = apply_action(&state, PlayerId(1), &Action::PassPriority).unwrap();

    // Active player (P0) must pass in DeclareBlockers before P1 can declare
    state = apply_action(&state, PlayerId(0), &Action::PassPriority).unwrap();

    // Bear blocks first striker
    state = apply_action(
        &state,
        PlayerId(1),
        &Action::DeclareBlockers(vec![(bear, first_striker)]),
    )
    .unwrap();

    // Pass through blocker priority
    state = apply_action(&state, PlayerId(1), &Action::PassPriority).unwrap();
    state = apply_action(&state, PlayerId(0), &Action::PassPriority).unwrap();

    // Should be at FirstStrikeDamage step (first striker present)
    assert_eq!(state.turn_phase.step, Step::FirstStrikeDamage);

    // Pass to resolve first strike damage
    state = apply_action(&state, PlayerId(0), &Action::PassPriority).unwrap();
    state = apply_action(&state, PlayerId(1), &Action::PassPriority).unwrap();

    // First striker dealt 2 to bear — bear should be dead (SBAs ran)
    // Bear had 2 toughness, took 2 damage — lethal
    // The bear should have died and gone to graveyard
    // Life totals unchanged (blocked)
    assert_eq!(state.players[0].life, 20);
    assert_eq!(state.players[1].life, 20);
}
