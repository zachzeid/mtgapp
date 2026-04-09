use colored::Colorize;
use mtg_engine::game::GameState;
use mtg_types::card::Card;
use mtg_types::object::GameObjectId;

pub fn display_game_state(state: &GameState) {
    println!("\n{}", "═".repeat(60).bright_blue());
    println!(
        "  Turn {} — {}'s turn — {:?} {:?}",
        state.turn_number,
        state.active_player().name.bright_yellow(),
        state.turn_phase.phase,
        state.turn_phase.step
    );
    if let Some(holder) = state.priority_holder() {
        println!("  Priority: {}", state.player(holder).name.bright_green());
    }
    println!("{}", "═".repeat(60).bright_blue());

    for player in &state.players {
        if player.has_lost {
            println!("  {} — {}", player.name.dimmed(), "LOST".red());
            continue;
        }
        println!(
            "\n  {} — Life: {} | Poison: {} | Mana: {}",
            player.name.bright_white().bold(),
            format!("{}", player.life).bright_red(),
            player.poison_counters,
            format_mana_pool(&player.mana_pool)
        );

        let hand_cards: Vec<String> = player
            .hand
            .iter()
            .filter_map(|&id| {
                let obj = state.object(id)?;
                let card = state.card(obj.card_id)?;
                Some(format_card_short(card, id))
            })
            .collect();
        println!("  Hand ({}): {}", hand_cards.len(), hand_cards.join(", "));
        println!("  Library: {} cards", player.library.len());
        println!("  Graveyard: {} cards", player.graveyard.len());
    }

    println!("\n  {}", "─ Battlefield ─".bright_cyan());
    if state.battlefield.is_empty() {
        println!("  (empty)");
    } else {
        for &obj_id in &state.battlefield {
            if let Some(obj) = state.object(obj_id) {
                if let Some(card) = state.card(obj.card_id) {
                    let tapped = if obj.tapped { " (tapped)" } else { "" };
                    let controller = &state.player(obj.controller).name;
                    println!(
                        "    [{}] {} — {} {}{}",
                        format!("{}", obj_id.0).dimmed(),
                        card.name.bright_white(),
                        controller,
                        format_pt(card),
                        tapped.yellow()
                    );
                }
            }
        }
    }

    if !state.stack.is_empty() {
        println!("\n  {}", "─ Stack ─".bright_magenta());
        for (i, &obj_id) in state.stack.iter().rev().enumerate() {
            if let Some(obj) = state.object(obj_id) {
                if let Some(card) = state.card(obj.card_id) {
                    println!("    {}. {}", i + 1, card.name);
                }
            }
        }
    }
    println!();
}

fn format_card_short(card: &Card, id: GameObjectId) -> String {
    let cost = if card.mana_cost.symbols.is_empty() {
        String::new()
    } else {
        format!(" ({})", card.mana_cost.cmc())
    };
    format!("[{}] {}{}", id.0, card.name, cost)
}

fn format_pt(card: &Card) -> String {
    match (card.power, card.toughness) {
        (Some(p), Some(t)) => format!("{}/{}", p, t),
        _ => String::new(),
    }
}

fn format_mana_pool(pool: &mtg_types::mana::ManaPool) -> String {
    let mut parts = Vec::new();
    if pool.white > 0 {
        parts.push(format!("{}W", pool.white));
    }
    if pool.blue > 0 {
        parts.push(format!("{}U", pool.blue));
    }
    if pool.black > 0 {
        parts.push(format!("{}B", pool.black));
    }
    if pool.red > 0 {
        parts.push(format!("{}R", pool.red));
    }
    if pool.green > 0 {
        parts.push(format!("{}G", pool.green));
    }
    if pool.colorless > 0 {
        parts.push(format!("{}C", pool.colorless));
    }
    if parts.is_empty() {
        "empty".dimmed().to_string()
    } else {
        parts.join(" ")
    }
}
