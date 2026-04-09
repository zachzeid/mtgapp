//! Integration test: plays a short game through the engine.

use mtg_cards::db::CardDatabase;
use mtg_engine::action::apply_action;
use mtg_engine::game::{new_game, GameConfig};
use mtg_engine::priority::give_priority_to_active_player;
use mtg_engine::turn::{Phase, Step, TurnPhase};
use mtg_engine::zones::draw_opening_hands;
use mtg_types::action::Action;
use mtg_types::card::CardId;
use mtg_types::format::FormatRules;
use mtg_types::player::PlayerId;

#[test]
fn test_basic_game_flow() {
    let db = CardDatabase::with_test_cards();
    let deck: Vec<CardId> = std::iter::repeat_n(CardId(1), 20).collect();

    let config = GameConfig {
        format_rules: FormatRules::standard(),
        players: vec![
            ("Alice".to_string(), deck.clone()),
            ("Bob".to_string(), deck),
        ],
        commanders: vec![None, None],
        seed: 42,
    };

    let registry = db.into_registry();
    let mut state = new_game(config, registry);

    draw_opening_hands(&mut state, 7).unwrap();
    assert_eq!(state.players[0].hand.len(), 7);
    assert_eq!(state.players[1].hand.len(), 7);
    assert_eq!(state.players[0].library.len(), 13);

    state.turn_phase = TurnPhase {
        phase: Phase::PreCombatMain,
        step: Step::Main,
    };
    give_priority_to_active_player(&mut state);

    // Alice plays a land
    let land_id = state.players[0].hand[0];
    state = apply_action(&state, PlayerId(0), &Action::PlayLand(land_id)).unwrap();
    assert_eq!(state.players[0].hand.len(), 6);
    assert_eq!(state.players[0].lands_played_this_turn, 1);
    assert_eq!(state.battlefield.len(), 1);

    // Both pass → advance to combat
    state = apply_action(&state, PlayerId(0), &Action::PassPriority).unwrap();
    state = apply_action(&state, PlayerId(1), &Action::PassPriority).unwrap();
    assert_eq!(state.turn_phase.phase, Phase::Combat);

    // Pass through all combat steps
    // BeginCombat
    state = apply_action(&state, PlayerId(0), &Action::PassPriority).unwrap();
    state = apply_action(&state, PlayerId(1), &Action::PassPriority).unwrap();
    // DeclareAttackers
    state = apply_action(&state, PlayerId(0), &Action::PassPriority).unwrap();
    state = apply_action(&state, PlayerId(1), &Action::PassPriority).unwrap();
    // DeclareBlockers
    state = apply_action(&state, PlayerId(0), &Action::PassPriority).unwrap();
    state = apply_action(&state, PlayerId(1), &Action::PassPriority).unwrap();
    // CombatDamage
    state = apply_action(&state, PlayerId(0), &Action::PassPriority).unwrap();
    state = apply_action(&state, PlayerId(1), &Action::PassPriority).unwrap();
    // EndCombat
    state = apply_action(&state, PlayerId(0), &Action::PassPriority).unwrap();
    state = apply_action(&state, PlayerId(1), &Action::PassPriority).unwrap();

    assert_eq!(state.turn_phase.phase, Phase::PostCombatMain);
}

#[test]
fn test_concession_ends_game() {
    let db = CardDatabase::with_test_cards();
    let deck: Vec<CardId> = std::iter::repeat_n(CardId(1), 10).collect();

    let config = GameConfig {
        format_rules: FormatRules::standard(),
        players: vec![
            ("Alice".to_string(), deck.clone()),
            ("Bob".to_string(), deck),
        ],
        commanders: vec![None, None],
        seed: 42,
    };

    let registry = db.into_registry();
    let mut state = new_game(config, registry);
    state.turn_phase = TurnPhase {
        phase: Phase::PreCombatMain,
        step: Step::Main,
    };
    give_priority_to_active_player(&mut state);

    let state = apply_action(&state, PlayerId(1), &Action::Concede).unwrap();
    assert!(state.game_over);
    assert_eq!(state.winner, Some(PlayerId(0)));
}

#[test]
fn test_state_serialization_roundtrip() {
    let db = CardDatabase::with_test_cards();
    let deck: Vec<CardId> = std::iter::repeat_n(CardId(1), 10).collect();

    let config = GameConfig {
        format_rules: FormatRules::standard(),
        players: vec![
            ("Alice".to_string(), deck.clone()),
            ("Bob".to_string(), deck),
        ],
        commanders: vec![None, None],
        seed: 42,
    };

    let registry = db.into_registry();
    let mut state = new_game(config, registry);
    draw_opening_hands(&mut state, 7).unwrap();

    let json = serde_json::to_string_pretty(&state).unwrap();
    let deserialized: mtg_engine::game::GameState = serde_json::from_str(&json).unwrap();

    assert_eq!(state.players.len(), deserialized.players.len());
    assert_eq!(state.turn_number, deserialized.turn_number);
    assert_eq!(state.objects.len(), deserialized.objects.len());
}
