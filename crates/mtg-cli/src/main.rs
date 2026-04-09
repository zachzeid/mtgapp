mod display;
mod input;

use clap::Parser;

use mtg_cards::db::CardDatabase;
use mtg_engine::action::apply_action;
use mtg_engine::game::{new_game, GameConfig};
use mtg_engine::priority::give_priority_to_active_player;
use mtg_engine::turn::{Phase, Step, TurnPhase};
use mtg_engine::zones::draw_opening_hands;
use mtg_types::card::CardId;
use mtg_types::format::FormatRules;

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

    state.turn_phase = TurnPhase {
        phase: Phase::PreCombatMain,
        step: Step::Main,
    };
    give_priority_to_active_player(&mut state);

    println!("Game started! {} players.", cli.players);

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

        display::display_game_state(&state);

        // Determine who needs to act
        let acting_player = if let Some(prompt) = &state.prompt {
            prompt.player
        } else if let Some(holder) = state.priority_holder() {
            holder
        } else {
            break;
        };

        let action = input::get_player_action(&state, acting_player);
        match apply_action(&state, acting_player, &action) {
            Ok(new_state) => {
                state = new_state;
            }
            Err(e) => {
                println!("  Error: {}", e);
            }
        }
    }
}
