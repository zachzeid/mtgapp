mod display;
mod input;

use std::collections::HashSet;

use clap::Parser;

use mtg_cards::db::CardDatabase;
use mtg_engine::action::apply_action;
use mtg_engine::game::{new_game, GameConfig};
use mtg_engine::zones::draw_opening_hands;
use mtg_types::action::Action;
use mtg_types::card::CardId;
use mtg_types::format::FormatRules;
use mtg_types::player::PlayerId;

#[derive(Parser)]
#[command(name = "mtg-cli", about = "MTG Arena Rules Engine — CLI Test Harness")]
struct Cli {
    /// Number of players (2-4)
    #[arg(short, long, default_value = "2")]
    players: u8,

    /// RNG seed for deterministic games
    #[arg(short, long, default_value = "42")]
    seed: u64,
}

fn main() {
    let cli = Cli::parse();

    println!("MTG Arena — Rules Engine CLI");
    println!("============================\n");

    let db = CardDatabase::with_test_cards();

    let deck: Vec<CardId> = std::iter::repeat_n(CardId(1), 17)
        .chain(std::iter::repeat_n(CardId(10), 6))
        .chain(std::iter::repeat_n(CardId(12), 4))
        .chain(std::iter::repeat_n(CardId(20), 3))
        .collect();

    let player_names: Vec<String> = (0..cli.players)
        .map(|i| format!("Player {}", i + 1))
        .collect();

    let players: Vec<(String, Vec<CardId>)> = player_names
        .iter()
        .map(|name| (name.clone(), deck.clone()))
        .collect();

    let commanders = vec![None; cli.players as usize];

    let config = GameConfig {
        format_rules: FormatRules::standard(),
        players,
        commanders,
        seed: cli.seed,
    };

    let registry = db.into_registry();
    let mut state = new_game(config, registry);

    draw_opening_hands(&mut state, 7).unwrap();

    // Advance through the beginning phase (untap auto-executes and advances to upkeep)
    let _ = mtg_engine::priority::advance_step(&mut state);

    println!("Game started! {} players.\n", cli.players);

    // Track which players have F6 active (auto-pass until their next turn)
    let mut f6_active: HashSet<PlayerId> = HashSet::new();
    let mut last_turn_number = state.turn_number;
    let mut last_active_player = state.turn_order[state.active_player_index];

    loop {
        if state.game_over {
            println!("\n  Game Over!");
            if let Some(winner) = state.winner {
                println!("  Winner: {}", state.player(winner).name);
            } else {
                println!("  Draw!");
            }
            break;
        }

        // Check if a new turn started — clear F6 for the new active player
        let current_active = state.turn_order[state.active_player_index];
        if state.turn_number != last_turn_number || current_active != last_active_player {
            f6_active.remove(&current_active);
            last_turn_number = state.turn_number;
            last_active_player = current_active;
        }

        // Determine who needs to act
        let acting_player = if let Some(prompt) = &state.prompt {
            prompt.player
        } else if let Some(holder) = state.priority_holder() {
            holder
        } else {
            break;
        };

        // If this player has F6 active, auto-pass (but not for prompts or combat declarations)
        if f6_active.contains(&acting_player) && state.prompt.is_none() {
            match apply_action(&state, acting_player, &Action::PassPriority) {
                Ok(new_state) => {
                    state = new_state;
                }
                Err(_) => {
                    // If auto-pass fails (e.g., combat step needs declaration), clear F6
                    f6_active.remove(&acting_player);
                }
            }
            continue;
        }

        display::display_game_state(&state);

        match input::get_player_action(&state, acting_player) {
            Some(action) => match apply_action(&state, acting_player, &action) {
                Ok(new_state) => {
                    state = new_state;
                }
                Err(e) => {
                    println!("  Error: {}", e);
                }
            },
            None => {
                // F6 pressed — enable auto-pass for this player
                println!(
                    "  {} will auto-pass for the rest of this turn.",
                    state.player(acting_player).name
                );
                f6_active.insert(acting_player);
                // Immediately pass this priority
                match apply_action(&state, acting_player, &Action::PassPriority) {
                    Ok(new_state) => {
                        state = new_state;
                    }
                    Err(e) => {
                        println!("  Error: {}", e);
                        f6_active.remove(&acting_player);
                    }
                }
            }
        }
    }
}
