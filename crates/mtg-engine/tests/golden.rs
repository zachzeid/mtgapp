//! Golden file tests — replay recorded game actions and verify state at checkpoints.

use mtg_cards::db::CardDatabase;
use mtg_engine::action::apply_action;
use mtg_engine::game::{new_game, GameConfig, GameState};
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

// --- Infrastructure ---

enum StateCheck {
    PlayerLife(PlayerId, i32),
    HandSize(PlayerId, usize),
    BattlefieldCountAtLeast(usize),
    StackEmpty,
    GameOver(bool),
    Winner(PlayerId),
}

struct Checkpoint {
    after_action: usize,
    description: &'static str,
    checks: Vec<StateCheck>,
}

fn run_golden_test(
    mut state: GameState,
    actions: Vec<(PlayerId, Action)>,
    checkpoints: Vec<Checkpoint>,
) {
    for (i, (player_id, action)) in actions.iter().enumerate() {
        match apply_action(&state, *player_id, action) {
            Ok(new_state) => state = new_state,
            Err(e) => panic!("Action {} ({:?}) failed: {}", i, action, e),
        }

        for cp in &checkpoints {
            if cp.after_action == i {
                for check in &cp.checks {
                    match check {
                        StateCheck::PlayerLife(pid, expected) => {
                            assert_eq!(
                                state.players[pid.0 as usize].life, *expected,
                                "Checkpoint '{}': Player {} life",
                                cp.description, pid.0
                            );
                        }
                        StateCheck::HandSize(pid, expected) => {
                            assert_eq!(
                                state.players[pid.0 as usize].hand.len(),
                                *expected,
                                "Checkpoint '{}': Player {} hand size",
                                cp.description,
                                pid.0
                            );
                        }
                        StateCheck::BattlefieldCountAtLeast(expected) => {
                            assert!(
                                state.battlefield.len() >= *expected,
                                "Checkpoint '{}': battlefield {} < {}",
                                cp.description,
                                state.battlefield.len(),
                                expected
                            );
                        }
                        StateCheck::StackEmpty => {
                            assert!(
                                state.stack.is_empty(),
                                "Checkpoint '{}': stack not empty",
                                cp.description
                            );
                        }
                        StateCheck::GameOver(expected) => {
                            assert_eq!(
                                state.game_over, *expected,
                                "Checkpoint '{}': game_over",
                                cp.description
                            );
                        }
                        StateCheck::Winner(pid) => {
                            assert_eq!(
                                state.winner,
                                Some(*pid),
                                "Checkpoint '{}': winner",
                                cp.description
                            );
                        }
                    }
                }
            }
        }
    }
}

fn setup_game_at_main_phase(seed: u64) -> GameState {
    let db = CardDatabase::with_test_cards();
    let deck: Vec<CardId> = std::iter::repeat_n(CardId(1), 12)
        .chain(std::iter::repeat_n(CardId(10), 4))
        .chain(std::iter::repeat_n(CardId(30), 4))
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
    // Jump to main phase for test simplicity
    state.turn_phase = TurnPhase {
        phase: Phase::PreCombatMain,
        step: Step::Main,
    };
    give_priority_to_active_player(&mut state);
    state
}

fn find_in_hand(state: &GameState, player: PlayerId, card_id: CardId) -> Option<GameObjectId> {
    state.players[player.0 as usize]
        .hand
        .iter()
        .find(|&&obj_id| state.objects.get(&obj_id).map(|o| o.card_id) == Some(card_id))
        .copied()
}

// --- Golden Test 1: Land and Pass ---

#[test]
fn golden_land_and_pass() {
    let state = setup_game_at_main_phase(42);
    let land_id = find_in_hand(&state, PlayerId(0), CardId(1)).unwrap();
    let hand_before = state.players[0].hand.len();

    let actions = vec![
        (PlayerId(0), Action::PlayLand(land_id)),
        (PlayerId(0), Action::PassPriority),
        (PlayerId(1), Action::PassPriority),
        // BeginCombat
        (PlayerId(0), Action::PassPriority),
        (PlayerId(1), Action::PassPriority),
        // DeclareAttackers
        (PlayerId(0), Action::PassPriority),
        (PlayerId(1), Action::PassPriority),
        // DeclareBlockers
        (PlayerId(0), Action::PassPriority),
        (PlayerId(1), Action::PassPriority),
        // CombatDamage
        (PlayerId(0), Action::PassPriority),
        (PlayerId(1), Action::PassPriority),
        // EndCombat
        (PlayerId(0), Action::PassPriority),
        (PlayerId(1), Action::PassPriority),
        // PostCombatMain
        (PlayerId(0), Action::PassPriority),
        (PlayerId(1), Action::PassPriority),
        // EndStep
        (PlayerId(0), Action::PassPriority),
        (PlayerId(1), Action::PassPriority),
    ];

    let checkpoints = vec![
        Checkpoint {
            after_action: 0,
            description: "after playing land",
            checks: vec![
                StateCheck::HandSize(PlayerId(0), hand_before - 1),
                StateCheck::BattlefieldCountAtLeast(1),
            ],
        },
        Checkpoint {
            after_action: 16,
            description: "end of turn",
            checks: vec![
                StateCheck::PlayerLife(PlayerId(0), 20),
                StateCheck::PlayerLife(PlayerId(1), 20),
            ],
        },
    ];

    run_golden_test(state, actions, checkpoints);
}

// --- Golden Test 2: Bolt Duel ---

#[test]
fn golden_bolt_duel() {
    let mut state = setup_game_at_main_phase(100);
    mana::add_mana(&mut state, PlayerId(0), Color::Red, 5);
    mana::add_mana(&mut state, PlayerId(1), Color::Red, 5);

    let bolt_a = find_in_hand(&state, PlayerId(0), CardId(30)).unwrap();

    let actions = vec![
        (
            PlayerId(0),
            Action::CastSpell(bolt_a, vec![Target::Player(PlayerId(1))]),
        ),
        (PlayerId(0), Action::PassPriority),
        (PlayerId(1), Action::PassPriority),
    ];

    let checkpoints = vec![
        Checkpoint {
            after_action: 0,
            description: "bolt on stack",
            checks: vec![StateCheck::PlayerLife(PlayerId(1), 20)],
        },
        Checkpoint {
            after_action: 2,
            description: "bolt resolved",
            checks: vec![
                StateCheck::PlayerLife(PlayerId(1), 17),
                StateCheck::StackEmpty,
            ],
        },
    ];

    run_golden_test(state, actions, checkpoints);
}

// --- Golden Test 3: Concession ---

#[test]
fn golden_concession() {
    let state = setup_game_at_main_phase(42);

    let actions = vec![(PlayerId(1), Action::Concede)];

    let checkpoints = vec![Checkpoint {
        after_action: 0,
        description: "after concession",
        checks: vec![StateCheck::GameOver(true), StateCheck::Winner(PlayerId(0))],
    }];

    run_golden_test(state, actions, checkpoints);
}
