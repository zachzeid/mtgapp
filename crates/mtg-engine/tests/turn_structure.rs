//! Scenario tests for MTG turn structure (rules 500-514).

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

fn setup_standard_game() -> mtg_engine::game::GameState {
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
    state
}

/// Rule 500.1: A turn consists of Beginning, Main, Combat, Main, Ending phases.
#[test]
fn test_rule_500_1_turn_has_all_phases() {
    let mut state = setup_standard_game();
    state.turn_phase = TurnPhase {
        phase: Phase::PreCombatMain,
        step: Step::Main,
    };
    give_priority_to_active_player(&mut state);

    let state = apply_action(&state, PlayerId(0), &Action::PassPriority).unwrap();
    let state = apply_action(&state, PlayerId(1), &Action::PassPriority).unwrap();
    assert_eq!(state.turn_phase.phase, Phase::Combat);
    assert_eq!(state.turn_phase.step, Step::BeginCombat);
}

/// Rule 505.1: Only the active player can play lands during their main phase.
#[test]
fn test_rule_505_1_only_active_player_plays_lands() {
    let mut state = setup_standard_game();
    state.turn_phase = TurnPhase {
        phase: Phase::PreCombatMain,
        step: Step::Main,
    };
    give_priority_to_active_player(&mut state);

    let bob_hand = state.players[1].hand[0];
    let result = apply_action(&state, PlayerId(1), &Action::PlayLand(bob_hand));
    assert!(result.is_err());
}

/// Rule 305.1: A player can only play one land per turn.
#[test]
fn test_rule_305_1_one_land_per_turn() {
    let mut state = setup_standard_game();
    state.turn_phase = TurnPhase {
        phase: Phase::PreCombatMain,
        step: Step::Main,
    };
    give_priority_to_active_player(&mut state);

    let land1 = state.players[0].hand[0];
    let state = apply_action(&state, PlayerId(0), &Action::PlayLand(land1)).unwrap();

    let land2 = state.players[0].hand[0];
    let result = apply_action(&state, PlayerId(0), &Action::PlayLand(land2));
    assert!(result.is_err());
}
