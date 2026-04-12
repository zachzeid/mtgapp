mod display;
mod input;

use std::collections::{HashMap, HashSet};
use std::path::Path;

use clap::Parser;

use mtg_cards::db::CardDatabase;
use mtg_cards::store::CardStore;
use mtg_engine::action::apply_action;
use mtg_engine::game::{new_game, GameConfig};
use mtg_engine::zones::draw_opening_hands;
use mtg_types::action::Action;
use mtg_types::card::{Card, CardId};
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

    /// Path to card binary cache (from import-cards.sh). Falls back to test cards if not found.
    #[arg(long, default_value = "data/cards.bin")]
    cards: String,

    /// AI players (comma-separated: p1, p2, or p1,p2)
    #[arg(long)]
    ai: Option<String>,

    /// Bedrock model ID for AI players
    #[arg(long, default_value = "us.anthropic.claude-sonnet-4-20250514-v1:0")]
    model: String,

    /// Show AI thinking/reasoning
    #[arg(long)]
    show_thoughts: bool,

    /// AWS region for Bedrock
    #[arg(long, default_value = "us-east-1")]
    region: String,
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();

    println!("MTG Arena — Rules Engine CLI");
    println!("============================\n");

    let cache_path = Path::new(&cli.cards);
    let (registry, deck) = if cache_path.exists() {
        match CardStore::load_from_cache(cache_path) {
            Ok(store) => {
                println!("Loaded {} cards from {}", store.len(), cache_path.display());
                let deck = build_real_deck(&store);
                let registry = store.into_registry();
                (registry, deck)
            }
            Err(e) => {
                println!("Failed to load card cache: {}. Using test cards.", e);
                build_test_setup()
            }
        }
    } else {
        println!(
            "No card cache found at {}. Using test cards.",
            cache_path.display()
        );
        println!("  Run ./scripts/import-cards.sh to import real cards.\n");
        build_test_setup()
    };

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

    // Parse AI players
    let mut ai_players: HashMap<PlayerId, mtg_ai::ai_player::AiPlayer> = HashMap::new();
    if let Some(ref ai_str) = cli.ai {
        let ai_config = mtg_ai::config::AiConfig {
            model_id: cli.model.clone(),
            region: cli.region.clone(),
            show_thoughts: cli.show_thoughts,
        };
        for part in ai_str.split(',') {
            match part.trim() {
                "p1" => {
                    let ai = mtg_ai::ai_player::AiPlayer::new(ai_config.clone())
                        .await
                        .expect("Failed to create AI");
                    ai_players.insert(PlayerId(0), ai);
                }
                "p2" => {
                    let ai = mtg_ai::ai_player::AiPlayer::new(ai_config.clone())
                        .await
                        .expect("Failed to create AI");
                    ai_players.insert(PlayerId(1), ai);
                }
                other => eprintln!("Unknown AI player: {}. Use p1 or p2.", other),
            }
        }
    }

    let mut state = new_game(config, registry);

    draw_opening_hands(&mut state, 7).unwrap();

    // Execute the first turn's untap step, then advance to upkeep
    mtg_engine::turn_actions::execute_untap_step(&mut state);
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

        // Before getting player action, check if this player is AI
        if let Some(ai) = ai_players.get(&acting_player) {
            // AI player
            match ai.choose_action(&state, acting_player).await {
                Ok(action) => {
                    let name = state.player(acting_player).name.clone();
                    println!("  [{}] {:?}", name, action);
                    match apply_action(&state, acting_player, &action) {
                        Ok(new_state) => {
                            state = new_state;
                        }
                        Err(e) => {
                            println!("  AI Error: {}", e);
                            if let Ok(s) =
                                apply_action(&state, acting_player, &Action::PassPriority)
                            {
                                state = s;
                            }
                        }
                    }
                }
                Err(e) => {
                    println!("  AI Error: {}. Passing.", e);
                    if let Ok(s) = apply_action(&state, acting_player, &Action::PassPriority) {
                        state = s;
                    }
                }
            }
            continue;
        }

        // Human player — existing code...

        // If this player has F6 active, auto-pass (but not for prompts or combat declarations)
        if f6_active.contains(&acting_player) && state.prompt.is_none() {
            match apply_action(&state, acting_player, &Action::PassPriority) {
                Ok(new_state) => {
                    state = new_state;
                }
                Err(_) => {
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
                // F6 pressed
                println!(
                    "  {} will auto-pass for the rest of this turn.",
                    state.player(acting_player).name
                );
                f6_active.insert(acting_player);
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

/// Build a deck from real card data, using well-known card names.
fn build_real_deck(store: &CardStore) -> Vec<CardId> {
    let mut deck = Vec::new();

    // Try to build a green creature deck with some removal
    let card_counts: Vec<(&str, usize)> = vec![
        ("Forest", 17),
        ("Mountain", 3),
        ("Grizzly Bears", 4),
        ("Llanowar Elves", 4),
        ("Giant Spider", 3),
        ("Giant Growth", 4),
        ("Lightning Bolt", 3),
        ("Naturalize", 2),
    ];

    for (name, count) in &card_counts {
        if let Some(card) = store.find_by_name(name) {
            for _ in 0..*count {
                deck.push(card.id);
            }
        }
    }

    // If we couldn't build a full deck, pad with forests
    if deck.len() < 40 {
        if let Some(forest) = store.find_by_name("Forest") {
            while deck.len() < 40 {
                deck.push(forest.id);
            }
        }
    }

    println!("Built deck with {} cards from real card data.", deck.len());
    deck
}

/// Fall back to test cards when no card cache is available.
fn build_test_setup() -> (HashMap<CardId, Card>, Vec<CardId>) {
    let db = CardDatabase::with_test_cards();
    let deck: Vec<CardId> = std::iter::repeat_n(CardId(1), 17)
        .chain(std::iter::repeat_n(CardId(10), 6))
        .chain(std::iter::repeat_n(CardId(12), 4))
        .chain(std::iter::repeat_n(CardId(20), 3))
        .collect();
    (db.into_registry(), deck)
}
