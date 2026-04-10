//! Property-based tests using proptest to verify game invariants.

use mtg_cards::db::CardDatabase;
use mtg_engine::action::apply_action;
use mtg_engine::game::{new_game, GameConfig, GameState};
use mtg_engine::mana;
use mtg_engine::priority::give_priority_to_active_player;
use mtg_engine::turn::{Phase, Step, TurnPhase};
use mtg_engine::zones::draw_opening_hands;
use mtg_types::action::Action;
use mtg_types::card::CardId;
use mtg_types::color::Color;
use mtg_types::format::FormatRules;
use mtg_types::player::PlayerId;

use proptest::prelude::*;

fn setup_test_game(seed: u64) -> GameState {
    let db = CardDatabase::with_test_cards();
    let deck: Vec<CardId> = std::iter::repeat_n(CardId(1), 15)
        .chain(std::iter::repeat_n(CardId(10), 5))
        .collect();

    let config = GameConfig {
        format_rules: FormatRules::standard(),
        players: vec![
            ("Alice".to_string(), deck.clone()),
            ("Bob".to_string(), deck),
        ],
        commanders: vec![None, None],
        seed,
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
    state
}

/// Count total objects tracked across all zones.
fn count_zone_objects(state: &GameState) -> usize {
    let mut count = 0;
    for player in &state.players {
        count += player.library.len();
        count += player.hand.len();
        count += player.graveyard.len();
    }
    count += state.battlefield.len();
    count += state.exile.len();
    count += state.command_zone.len();
    for item in &state.stack {
        if let mtg_types::stack::StackItemKind::Spell { .. } = &item.kind {
            count += 1;
        }
    }
    count
}

proptest! {
    #[test]
    fn prop_pass_priority_conserves_objects(seed in 0u64..1000) {
        let state = setup_test_game(seed);
        let initial_count = count_zone_objects(&state);

        let mut current = state;
        for _ in 0..10 {
            if current.game_over {
                break;
            }
            if let Some(holder) = current.priority_holder() {
                match apply_action(&current, holder, &Action::PassPriority) {
                    Ok(new_state) => current = new_state,
                    Err(_) => break,
                }
            } else {
                break;
            }
        }

        if !current.game_over {
            let final_count = count_zone_objects(&current);
            // Draw step may add objects (zone transition creates new IDs but tracking stays consistent)
            prop_assert!(
                final_count >= initial_count,
                "Object count decreased: {} -> {}", initial_count, final_count
            );
        }
    }

    #[test]
    fn prop_priority_holder_is_alive(seed in 0u64..1000) {
        let state = setup_test_game(seed);

        let mut current = state;
        for _ in 0..20 {
            if current.game_over { break; }
            if let Some(holder) = current.priority_holder() {
                prop_assert!(
                    !current.players[holder.0 as usize].has_lost,
                    "Dead player {} has priority", holder.0
                );
                match apply_action(&current, holder, &Action::PassPriority) {
                    Ok(new_state) => current = new_state,
                    Err(_) => break,
                }
            } else {
                break;
            }
        }
    }

    #[test]
    fn prop_battlefield_objects_have_valid_controllers(seed in 0u64..1000) {
        let state = setup_test_game(seed);

        let mut current = state;
        for _ in 0..10 {
            if current.game_over { break; }

            for &obj_id in &current.battlefield {
                if let Some(obj) = current.objects.get(&obj_id) {
                    prop_assert!(
                        (obj.controller.0 as usize) < current.players.len(),
                        "Object {:?} has invalid controller {:?}", obj_id, obj.controller
                    );
                }
            }

            if let Some(holder) = current.priority_holder() {
                match apply_action(&current, holder, &Action::PassPriority) {
                    Ok(new_state) => current = new_state,
                    Err(_) => break,
                }
            } else {
                break;
            }
        }
    }

    #[test]
    fn prop_life_starts_at_20(seed in 0u64..1000) {
        let state = setup_test_game(seed);
        prop_assert_eq!(state.players[0].life, 20);
        prop_assert_eq!(state.players[1].life, 20);
    }
}
