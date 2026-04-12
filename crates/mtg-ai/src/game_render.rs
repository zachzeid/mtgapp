//! Render game state to text for the LLM.

use mtg_engine::game::GameState;
use mtg_types::color::Color;
use mtg_types::mana::{ManaCost, ManaPool, ManaSymbol};
use mtg_types::player::PlayerId;

/// Render the game state from a specific player's perspective.
pub fn render_game_state(state: &GameState, player_id: PlayerId) -> String {
    let mut output = String::new();
    let player = state.player(player_id);

    // Player's status
    output.push_str(&format!(
        "=== Your Status (Player {}) ===\n",
        player_id.0 + 1
    ));
    output.push_str(&format!(
        "Life: {} | Mana Pool: {}\n",
        player.life,
        format_mana_pool(&player.mana_pool)
    ));

    // Hand
    output.push_str(&format!("Hand ({}):\n", player.hand.len()));
    for &obj_id in &player.hand {
        if let Some(obj) = state.object(obj_id) {
            if let Some(card) = state.card(obj.card_id) {
                let cost = if card.mana_cost.symbols.is_empty() {
                    String::new()
                } else {
                    format!(", {}", format_mana_cost(&card.mana_cost))
                };
                let pt = match (card.power, card.toughness) {
                    (Some(p), Some(t)) => format!(", {}/{}", p, t),
                    _ => String::new(),
                };
                let keywords = if card.keywords.is_empty() {
                    String::new()
                } else {
                    let kws: Vec<String> =
                        card.keywords.iter().map(|k| format!("{:?}", k)).collect();
                    format!(" ({})", kws.join(", "))
                };
                let type_line = format_type_line(card);
                output.push_str(&format!(
                    "  - [{}] {} — {}{}{}{}\n",
                    obj_id.0, card.name, type_line, cost, pt, keywords
                ));
                if !card.oracle_text.is_empty() {
                    output.push_str(&format!("    \"{}\"\n", card.oracle_text));
                }
            }
        }
    }

    // Battlefield - your permanents
    output.push_str("\n=== Battlefield ===\n");
    output.push_str("Your permanents:\n");
    let mut has_own = false;
    for &obj_id in &state.battlefield {
        if let Some(obj) = state.object(obj_id) {
            let stats = mtg_engine::effects::calculate_effective_stats(state, obj_id);
            let controller = stats
                .as_ref()
                .map(|s| s.controller)
                .unwrap_or(obj.controller);
            if controller != player_id {
                continue;
            }
            has_own = true;
            if let Some(card) = state.card(obj.card_id) {
                let pt = stats
                    .as_ref()
                    .map(|s| format!(" {}/{}", s.power, s.toughness))
                    .unwrap_or_default();
                let tapped = if obj.tapped { " (tapped)" } else { "" };
                let sick = if obj.summoning_sick && card.is_creature() {
                    " (summoning sick)"
                } else {
                    ""
                };
                let kw = stats
                    .as_ref()
                    .map(|s| {
                        if s.keywords.is_empty() {
                            String::new()
                        } else {
                            let kws: Vec<String> =
                                s.keywords.iter().map(|k| format!("{:?}", k)).collect();
                            format!(" ({})", kws.join(", "))
                        }
                    })
                    .unwrap_or_default();
                output.push_str(&format!(
                    "  - [{}] {}{}{}{}{}\n",
                    obj_id.0, card.name, pt, kw, tapped, sick
                ));
            }
        }
    }
    if !has_own {
        output.push_str("  (none)\n");
    }

    // Battlefield - opponent's permanents
    for &opp_id in &state.turn_order {
        if opp_id == player_id {
            continue;
        }
        let opp = state.player(opp_id);
        output.push_str(&format!(
            "\nOpponent's permanents (Player {}, Life: {}):\n",
            opp_id.0 + 1,
            opp.life
        ));
        let mut has_opp = false;
        for &obj_id in &state.battlefield {
            if let Some(obj) = state.object(obj_id) {
                let stats = mtg_engine::effects::calculate_effective_stats(state, obj_id);
                let controller = stats
                    .as_ref()
                    .map(|s| s.controller)
                    .unwrap_or(obj.controller);
                if controller != opp_id {
                    continue;
                }
                has_opp = true;
                if let Some(card) = state.card(obj.card_id) {
                    let pt = stats
                        .as_ref()
                        .map(|s| format!(" {}/{}", s.power, s.toughness))
                        .unwrap_or_default();
                    let tapped = if obj.tapped { " (tapped)" } else { "" };
                    let kw = stats
                        .as_ref()
                        .map(|s| {
                            if s.keywords.is_empty() {
                                String::new()
                            } else {
                                let kws: Vec<String> =
                                    s.keywords.iter().map(|k| format!("{:?}", k)).collect();
                                format!(" ({})", kws.join(", "))
                            }
                        })
                        .unwrap_or_default();
                    output.push_str(&format!(
                        "  - [{}] {}{}{}{}\n",
                        obj_id.0, card.name, pt, kw, tapped
                    ));
                }
            }
        }
        if !has_opp {
            output.push_str("  (none)\n");
        }
        output.push_str(&format!("  Cards in hand: {}\n", opp.hand.len()));
    }

    // Game info
    output.push_str(&format!(
        "\n=== Game State ===\nTurn {} — {:?} {:?}\n",
        state.turn_number, state.turn_phase.phase, state.turn_phase.step
    ));
    let active = state.active_player();
    output.push_str(&format!("Active player: Player {}\n", active.id.0 + 1));

    // Stack
    if !state.stack.is_empty() {
        output.push_str("Stack:\n");
        for (i, item) in state.stack.iter().rev().enumerate() {
            let desc = item.description();
            let source_name = state
                .object(item.source)
                .and_then(|o| state.card(o.card_id))
                .map(|c| c.name.clone())
                .unwrap_or_else(|| "Unknown".to_string());
            output.push_str(&format!("  {}. {} ({})\n", i + 1, source_name, desc));
        }
    } else {
        output.push_str("Stack: (empty)\n");
    }

    // Combat state
    if let Some(combat) = &state.combat_state {
        if !combat.attackers.is_empty() {
            output.push_str("Combat:\n");
            for &(atk_id, ref target) in &combat.attackers {
                let name = state
                    .object(atk_id)
                    .and_then(|o| state.card(o.card_id))
                    .map(|c| c.name.clone())
                    .unwrap_or_else(|| "Unknown".to_string());
                output.push_str(&format!("  {} attacking {:?}\n", name, target));
            }
        }
    }

    output
}

fn format_mana_pool(pool: &ManaPool) -> String {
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
        "empty".to_string()
    } else {
        parts.join(" ")
    }
}

fn format_mana_cost(cost: &ManaCost) -> String {
    cost.symbols
        .iter()
        .map(|s| match s {
            ManaSymbol::Colored(c) => match c {
                Color::White => "{W}",
                Color::Blue => "{U}",
                Color::Black => "{B}",
                Color::Red => "{R}",
                Color::Green => "{G}",
            }
            .to_string(),
            ManaSymbol::Generic(n) => format!("{{{}}}", n),
            ManaSymbol::Colorless(n) => format!("{{C{}}}", n),
            ManaSymbol::X => "{X}".to_string(),
        })
        .collect::<Vec<_>>()
        .join("")
}

fn format_type_line(card: &mtg_types::card::Card) -> String {
    let mut parts = Vec::new();
    for st in &card.supertypes {
        parts.push(format!("{:?}", st));
    }
    for ct in &card.card_types {
        parts.push(format!("{:?}", ct));
    }
    if !card.subtypes.is_empty() {
        parts.push(format!("— {}", card.subtypes.join(" ")));
    }
    parts.join(" ")
}
