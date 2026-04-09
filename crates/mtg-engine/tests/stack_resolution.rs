//! Scenario tests for the stack and spell resolution (rules 601, 602, 608).

use mtg_cards::db::CardDatabase;
use mtg_engine::action::apply_action;
use mtg_engine::game::{new_game, GameConfig};
use mtg_engine::mana;
use mtg_engine::priority::give_priority_to_active_player;
use mtg_engine::turn::{Phase, Step, TurnPhase};
use mtg_engine::zones::draw_opening_hands;
use mtg_types::action::{Action, Target};
use mtg_types::card::CardId;
use mtg_types::color::Color;
use mtg_types::format::FormatRules;
use mtg_types::object::GameObjectId;
use mtg_types::player::PlayerId;

fn setup_game() -> mtg_engine::game::GameState {
    let db = CardDatabase::with_test_cards();
    // Deck with forests (1), grizzly bears (10), and lightning bolts (30)
    let deck: Vec<CardId> = std::iter::repeat_n(CardId(1), 10)
        .chain(std::iter::repeat_n(CardId(10), 5))
        .chain(std::iter::repeat_n(CardId(30), 5))
        .collect();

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
    state.turn_phase = TurnPhase {
        phase: Phase::PreCombatMain,
        step: Step::Main,
    };
    give_priority_to_active_player(&mut state);
    mana::add_mana(&mut state, PlayerId(0), Color::Green, 5);
    mana::add_mana(&mut state, PlayerId(0), Color::Red, 5);
    mana::add_mana(&mut state, PlayerId(1), Color::Green, 5);
    mana::add_mana(&mut state, PlayerId(1), Color::Red, 5);
    state
}

fn find_in_hand(
    state: &mtg_engine::game::GameState,
    player: PlayerId,
    card_id: CardId,
) -> Option<GameObjectId> {
    state.players[player.0 as usize]
        .hand
        .iter()
        .find(|&&obj_id| state.objects.get(&obj_id).map(|o| o.card_id) == Some(card_id))
        .copied()
}

/// Rule 601: Casting a spell puts it on the stack.
#[test]
fn test_rule_601_cast_spell_goes_on_stack() {
    let state = setup_game();
    if let Some(bolt_id) = find_in_hand(&state, PlayerId(0), CardId(30)) {
        let state = apply_action(
            &state,
            PlayerId(0),
            &Action::CastSpell(bolt_id, vec![Target::Player(PlayerId(1))]),
        )
        .unwrap();
        assert_eq!(state.stack.len(), 1);
        assert_eq!(state.players[1].life, 20); // not resolved yet
    }
}

/// Rule 608.2: Resolving a spell executes its effect.
#[test]
fn test_rule_608_2_resolve_spell_executes_effect() {
    let state = setup_game();
    if let Some(bolt_id) = find_in_hand(&state, PlayerId(0), CardId(30)) {
        let state = apply_action(
            &state,
            PlayerId(0),
            &Action::CastSpell(bolt_id, vec![Target::Player(PlayerId(1))]),
        )
        .unwrap();

        // Both pass — bolt resolves
        let state = apply_action(&state, PlayerId(0), &Action::PassPriority).unwrap();
        let state = apply_action(&state, PlayerId(1), &Action::PassPriority).unwrap();

        assert_eq!(state.players[1].life, 17);
        assert!(state.stack.is_empty());
    }
}

/// Rule 601.2: Responding to a spell — stack is LIFO.
#[test]
fn test_rule_601_2_respond_to_spell_lifo() {
    let mut state = setup_game();

    if let Some(bolt_id) = find_in_hand(&state, PlayerId(0), CardId(30)) {
        state = apply_action(
            &state,
            PlayerId(0),
            &Action::CastSpell(bolt_id, vec![Target::Player(PlayerId(1))]),
        )
        .unwrap();
    }
    assert_eq!(state.stack.len(), 1);

    // Alice passes
    state = apply_action(&state, PlayerId(0), &Action::PassPriority).unwrap();

    // Bob has priority — stack has 1 item
    assert_eq!(state.priority_holder(), Some(PlayerId(1)));
    assert_eq!(state.stack.len(), 1);
}
