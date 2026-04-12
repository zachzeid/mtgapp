//! Standalone AI-vs-AI game runner.

use clap::Parser;
use std::collections::HashMap;
use std::path::Path;

use mtg_ai::ai_player::AiPlayer;
use mtg_ai::config::AiConfig;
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
#[command(name = "mtg-ai", about = "MTG Arena — AI vs AI Game")]
struct Cli {
    /// Bedrock model ID
    #[arg(long, default_value = "us.anthropic.claude-sonnet-4-20250514-v1:0")]
    model: String,

    /// AWS region
    #[arg(long, default_value = "us-east-1")]
    region: String,

    /// Show AI thinking/reasoning
    #[arg(long)]
    show_thoughts: bool,

    /// RNG seed for deterministic games
    #[arg(short, long, default_value = "42")]
    seed: u64,

    /// Path to card binary cache
    #[arg(long, default_value = "data/cards.bin")]
    cards: String,

    /// Maximum number of actions before the game is forced to end
    #[arg(long, default_value = "500")]
    max_actions: usize,
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();

    println!("MTG Arena — AI vs AI Game");
    println!("=========================");
    println!("Model: {}", cli.model);
    println!("Region: {}", cli.region);
    println!();

    let config = AiConfig {
        model_id: cli.model.clone(),
        region: cli.region.clone(),
        show_thoughts: cli.show_thoughts,
    };

    let ai1 = match AiPlayer::new(config.clone()).await {
        Ok(ai) => ai,
        Err(e) => {
            eprintln!("Failed to create AI player 1: {}", e);
            return;
        }
    };
    let ai2 = match AiPlayer::new(config).await {
        Ok(ai) => ai,
        Err(e) => {
            eprintln!("Failed to create AI player 2: {}", e);
            return;
        }
    };

    // Load cards
    let cache_path = Path::new(&cli.cards);
    let (registry, deck) = if cache_path.exists() {
        match CardStore::load_from_cache(cache_path) {
            Ok(store) => {
                println!("Loaded {} cards from {}", store.len(), cache_path.display());
                let deck = build_deck(&store);
                let registry = store.into_registry();
                (registry, deck)
            }
            Err(e) => {
                println!("Failed to load cache: {}. Using test cards.", e);
                build_test_setup()
            }
        }
    } else {
        println!("No card cache. Using test cards.");
        build_test_setup()
    };

    let config = GameConfig {
        format_rules: FormatRules::standard(),
        players: vec![
            ("AI Player 1".to_string(), deck.clone()),
            ("AI Player 2".to_string(), deck),
        ],
        commanders: vec![None, None],
        seed: cli.seed,
    };

    let mut state = new_game(config, registry);
    draw_opening_hands(&mut state, 7).unwrap();
    mtg_engine::turn_actions::execute_untap_step(&mut state);
    let _ = mtg_engine::priority::advance_step(&mut state);

    println!("Game started!\n");

    let mut action_count = 0;

    loop {
        if state.game_over {
            println!("\n=== Game Over! ===");
            if let Some(winner) = state.winner {
                println!("Winner: {}", state.player(winner).name);
            } else {
                println!("Draw!");
            }
            println!("Total actions: {}", action_count);
            break;
        }

        if action_count >= cli.max_actions {
            println!("\n=== Game stopped after {} actions ===", action_count);
            println!("Player 1 life: {}", state.players[0].life);
            println!("Player 2 life: {}", state.players[1].life);
            break;
        }

        let acting_player = if let Some(prompt) = &state.prompt {
            prompt.player
        } else if let Some(holder) = state.priority_holder() {
            holder
        } else {
            break;
        };

        let ai = if acting_player == PlayerId(0) {
            &ai1
        } else {
            &ai2
        };

        match ai.choose_action(&state, acting_player).await {
            Ok(action) => {
                // Print the action
                let player_name = state.player(acting_player).name.clone();
                println!(
                    "  [{}] {:?}",
                    player_name,
                    summarize_action(&state, &action)
                );

                match apply_action(&state, acting_player, &action) {
                    Ok(new_state) => {
                        state = new_state;
                        action_count += 1;
                    }
                    Err(e) => {
                        eprintln!("  Error applying action: {}", e);
                        // Try passing instead
                        if let Ok(new_state) =
                            apply_action(&state, acting_player, &Action::PassPriority)
                        {
                            state = new_state;
                            action_count += 1;
                        }
                    }
                }
            }
            Err(e) => {
                eprintln!("  AI error: {}. Passing priority.", e);
                if let Ok(new_state) = apply_action(&state, acting_player, &Action::PassPriority) {
                    state = new_state;
                    action_count += 1;
                }
            }
        }
    }
}

fn summarize_action(state: &mtg_engine::game::GameState, action: &Action) -> String {
    match action {
        Action::PassPriority => "Pass priority".to_string(),
        Action::PlayLand(id) => {
            let name = state
                .object(*id)
                .and_then(|o| state.card(o.card_id))
                .map(|c| c.name.clone())
                .unwrap_or_default();
            format!("Play land: {}", name)
        }
        Action::CastSpell(id, targets) => {
            let name = state
                .object(*id)
                .and_then(|o| state.card(o.card_id))
                .map(|c| c.name.clone())
                .unwrap_or_default();
            format!("Cast {} (targets: {:?})", name, targets)
        }
        Action::ActivateAbility(id, _, _) => {
            let name = state
                .object(*id)
                .and_then(|o| state.card(o.card_id))
                .map(|c| c.name.clone())
                .unwrap_or_default();
            format!("Activate ability: {}", name)
        }
        Action::DeclareAttackers(attackers) => {
            if attackers.is_empty() {
                "No attackers".to_string()
            } else {
                let names: Vec<String> = attackers
                    .iter()
                    .map(|(id, _)| {
                        state
                            .object(*id)
                            .and_then(|o| state.card(o.card_id))
                            .map(|c| c.name.clone())
                            .unwrap_or_default()
                    })
                    .collect();
                format!("Attack with: {}", names.join(", "))
            }
        }
        Action::DeclareBlockers(blockers) => {
            if blockers.is_empty() {
                "No blockers".to_string()
            } else {
                format!("{} blockers declared", blockers.len())
            }
        }
        Action::Concede => "Concede".to_string(),
        _ => format!("{:?}", action),
    }
}

fn build_deck(store: &CardStore) -> Vec<CardId> {
    let mut deck = Vec::new();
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
    if deck.len() < 40 {
        if let Some(forest) = store.find_by_name("Forest") {
            while deck.len() < 40 {
                deck.push(forest.id);
            }
        }
    }
    deck
}

fn build_test_setup() -> (HashMap<CardId, Card>, Vec<CardId>) {
    let db = CardDatabase::with_test_cards();
    let deck: Vec<CardId> = std::iter::repeat_n(CardId(1), 17)
        .chain(std::iter::repeat_n(CardId(10), 6))
        .chain(std::iter::repeat_n(CardId(12), 4))
        .chain(std::iter::repeat_n(CardId(20), 3))
        .collect();
    (db.into_registry(), deck)
}
