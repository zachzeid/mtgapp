use std::io::{self, Write};

use mtg_engine::game::GameState;
use mtg_types::action::{Action, AttackTarget, Choice, Target};
use mtg_types::object::GameObjectId;
use mtg_types::player::PlayerId;
use mtg_types::prompt::PromptKind;

/// Returns None if the player pressed F6 (auto-pass rest of turn).
pub fn get_player_action(state: &GameState, player_id: PlayerId) -> Option<Action> {
    // If there's a prompt, handle it
    if let Some(prompt) = &state.prompt {
        if prompt.player == player_id {
            return handle_prompt(state, prompt);
        }
    }

    // Combat: Declare Attackers (only if not yet declared this step)
    if state.turn_phase.step == mtg_engine::turn::Step::DeclareAttackers
        && state.turn_order[state.active_player_index] == player_id
        && state.combat_state.is_none()
    {
        return handle_declare_attackers(state, player_id);
    }

    // Combat: Declare Blockers (only if attackers declared but no blockers yet)
    if state.turn_phase.step == mtg_engine::turn::Step::DeclareBlockers
        && state.turn_order[state.active_player_index] != player_id
        && state
            .combat_state
            .as_ref()
            .is_some_and(|c| !c.blockers_declared && !c.attackers.is_empty())
    {
        return handle_declare_blockers(state, player_id);
    }

    let player = state.player(player_id);
    println!("  Actions available to {}:", player.name);
    println!("    [p] Pass priority  [f6] Pass rest of turn  [i <id>] Inspect card");
    println!("    [q] Concede");

    // Show tappable lands/mana abilities on the battlefield
    let mut tappable: Vec<(GameObjectId, String, usize)> = vec![];
    for &obj_id in &state.battlefield {
        if let Some(obj) = state.object(obj_id) {
            let stats = mtg_engine::effects::calculate_effective_stats(state, obj_id);
            let controller = stats
                .as_ref()
                .map(|s| s.controller)
                .unwrap_or(obj.controller);
            if controller != player_id || obj.tapped {
                continue;
            }
            if let Some(card) = state.card(obj.card_id) {
                for (i, ability) in card.abilities.iter().enumerate() {
                    if let mtg_types::ability::AbilityDef::Activated(act) = ability {
                        if act.tap_cost {
                            if let mtg_types::effect::Effect::AddMana { .. } = &act.effect {
                                tappable.push((obj_id, card.name.clone(), i));
                            }
                        }
                    }
                }
            }
        }
    }
    if !tappable.is_empty() {
        for (id, name, _) in &tappable {
            println!("    [t {}] Tap {} for mana", id.0, name);
        }
    }

    // Show playable lands
    if state.turn_phase.step.allows_sorcery_speed()
        && player.can_play_land()
        && state.stack.is_empty()
    {
        let lands: Vec<(GameObjectId, String)> = player
            .hand
            .iter()
            .filter_map(|&id| {
                let obj = state.object(id)?;
                let card = state.card(obj.card_id)?;
                if card.is_land() {
                    Some((id, card.name.clone()))
                } else {
                    None
                }
            })
            .collect();
        for (id, name) in &lands {
            println!("    [l {}] Play land: {}", id.0, name);
        }
    }

    // Show castable spells (check against current mana pool)
    let spells: Vec<(GameObjectId, String, u32)> = player
        .hand
        .iter()
        .filter_map(|&id| {
            let obj = state.object(id)?;
            let card = state.card(obj.card_id)?;
            if card.is_land() {
                return None;
            }
            if player.mana_pool.can_pay(&card.mana_cost) {
                Some((id, card.name.clone(), card.mana_cost.cmc()))
            } else {
                None
            }
        })
        .collect();
    for (id, name, cmc) in &spells {
        println!("    [c {} <target>] Cast {} (CMC {})", id.0, name, cmc);
    }

    loop {
        print!("  > ");
        io::stdout().flush().unwrap();

        let mut input = String::new();
        io::stdin().read_line(&mut input).unwrap();
        let input = input.trim();

        if input == "p" {
            return Some(Action::PassPriority);
        }
        if input == "f6" {
            return None; // signal F6 to the game loop
        }
        if input == "q" {
            return Some(Action::Concede);
        }
        // Inspect a card by object ID
        if let Some(rest) = input.strip_prefix("i ") {
            if let Ok(id) = rest.trim().parse::<u64>() {
                inspect_card(state, GameObjectId(id));
            } else {
                println!("  Usage: i <object_id>");
            }
            continue;
        }
        // Tap a land for mana (mana ability — activates immediately, no stack)
        if let Some(rest) = input.strip_prefix("t ") {
            if let Ok(id) = rest.trim().parse::<u64>() {
                // Find the mana ability index for this permanent
                let ability_idx = tappable
                    .iter()
                    .find(|(obj_id, _, _)| obj_id.0 == id)
                    .map(|(_, _, idx)| *idx);
                if let Some(idx) = ability_idx {
                    return Some(Action::ActivateAbility(GameObjectId(id), idx, vec![]));
                }
                println!("  Can't tap that permanent for mana.");
                continue;
            }
        }
        if let Some(rest) = input.strip_prefix("l ") {
            if let Ok(id) = rest.trim().parse::<u64>() {
                return Some(Action::PlayLand(GameObjectId(id)));
            }
        }
        if let Some(rest) = input.strip_prefix("c ") {
            let parts: Vec<&str> = rest.split_whitespace().collect();
            if let Some(id_str) = parts.first() {
                if let Ok(id) = id_str.parse::<u64>() {
                    let targets: Vec<Target> = parts[1..]
                        .iter()
                        .filter_map(|&t| {
                            if let Some(pid) = t.strip_prefix('p') {
                                pid.parse::<u8>().ok().map(|p| Target::Player(PlayerId(p)))
                            } else {
                                t.parse::<u64>()
                                    .ok()
                                    .map(|o| Target::Object(GameObjectId(o)))
                            }
                        })
                        .collect();
                    return Some(Action::CastSpell(GameObjectId(id), targets));
                }
            }
        }
        println!("  Invalid input. Try again.");
    }
}

fn handle_declare_attackers(state: &GameState, player_id: PlayerId) -> Option<Action> {
    println!("  Declare attackers (or 'p' to pass without attacking):");

    // Show eligible attackers
    let mut eligible = vec![];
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
            if mtg_engine::combat::can_attack(state, obj_id).is_ok() {
                let card_name = state
                    .card(obj.card_id)
                    .map(|c| c.name.as_str())
                    .unwrap_or("?");
                let pt = stats
                    .as_ref()
                    .map(|s| format!("{}/{}", s.power, s.toughness))
                    .unwrap_or_default();
                println!("    [a {} p<N>] {} {}", obj_id.0, card_name, pt);
                eligible.push(obj_id);
            }
        }
    }

    if eligible.is_empty() {
        println!("    No eligible attackers.");
        return Some(Action::DeclareAttackers(vec![]));
    }
    println!("    [d] Done declaring / [p] Pass (no attackers)");

    let mut attackers: Vec<(GameObjectId, AttackTarget)> = vec![];

    loop {
        print!("  > ");
        io::stdout().flush().unwrap();
        let mut input = String::new();
        io::stdin().read_line(&mut input).unwrap();
        let input = input.trim();

        if input == "d" {
            return Some(Action::DeclareAttackers(attackers));
        }
        if input == "p" {
            return Some(Action::DeclareAttackers(vec![]));
        }
        if let Some(rest) = input.strip_prefix("a ") {
            let parts: Vec<&str> = rest.split_whitespace().collect();
            if parts.len() == 2 {
                if let Ok(id) = parts[0].parse::<u64>() {
                    if let Some(pid) = parts[1].strip_prefix('p') {
                        if let Ok(p) = pid.parse::<u8>() {
                            attackers.push((GameObjectId(id), AttackTarget::Player(PlayerId(p))));
                            println!("    Added attacker {} targeting player {}", id, p);
                            continue;
                        }
                    }
                }
            }
        }
        println!("    Invalid input. Use 'a <id> p<player>', 'd' to submit, or 'p' to pass.");
    }
}

fn handle_declare_blockers(state: &GameState, player_id: PlayerId) -> Option<Action> {
    println!("  Declare blockers (or 'd' to submit with no blockers):");

    // Show attackers
    if let Some(combat) = &state.combat_state {
        println!("  Attackers:");
        for &(atk_id, ref target) in &combat.attackers {
            if let Some(obj) = state.object(atk_id) {
                let name = state
                    .card(obj.card_id)
                    .map(|c| c.name.as_str())
                    .unwrap_or("?");
                let stats = mtg_engine::effects::calculate_effective_stats(state, atk_id);
                let pt = stats
                    .as_ref()
                    .map(|s| format!("{}/{}", s.power, s.toughness))
                    .unwrap_or_default();
                println!("    [{}] {} {} -> {:?}", atk_id.0, name, pt, target);
            }
        }
    }

    // Show eligible blockers
    println!("  Your creatures:");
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
            let card = state.card(obj.card_id);
            if card.is_some_and(|c| c.is_creature()) && !obj.tapped {
                let name = card.map(|c| c.name.as_str()).unwrap_or("?");
                let pt = stats
                    .as_ref()
                    .map(|s| format!("{}/{}", s.power, s.toughness))
                    .unwrap_or_default();
                println!("    [b {} <attacker_id>] {} {}", obj_id.0, name, pt);
            }
        }
    }
    println!("    [d] Done declaring");

    let mut blockers: Vec<(GameObjectId, GameObjectId)> = vec![];

    loop {
        print!("  > ");
        io::stdout().flush().unwrap();
        let mut input = String::new();
        io::stdin().read_line(&mut input).unwrap();
        let input = input.trim();

        if input == "d" {
            return Some(Action::DeclareBlockers(blockers));
        }
        if let Some(rest) = input.strip_prefix("b ") {
            let parts: Vec<&str> = rest.split_whitespace().collect();
            if parts.len() == 2 {
                if let (Ok(blocker), Ok(attacker)) =
                    (parts[0].parse::<u64>(), parts[1].parse::<u64>())
                {
                    blockers.push((GameObjectId(blocker), GameObjectId(attacker)));
                    println!("    {} blocks {}", blocker, attacker);
                    continue;
                }
            }
        }
        println!("    Invalid input. Use 'b <blocker_id> <attacker_id>' or 'd' to submit.");
    }
}

fn handle_prompt(state: &GameState, prompt: &mtg_types::prompt::EnginePrompt) -> Option<Action> {
    match &prompt.kind {
        PromptKind::LegendaryChoice { name, options } => {
            println!(
                "  {} must choose which {} to keep:",
                state.player(prompt.player).name,
                name
            );
            for &obj_id in options {
                println!("    [{}]", obj_id.0);
            }
            loop {
                print!("  > ");
                io::stdout().flush().unwrap();
                let mut input = String::new();
                io::stdin().read_line(&mut input).unwrap();
                if let Ok(id) = input.trim().parse::<u64>() {
                    return Some(Action::MakeChoice(Choice::ChooseCards(vec![GameObjectId(
                        id,
                    )])));
                }
                println!("  Invalid input.");
            }
        }
        PromptKind::OrderTriggers(triggers) => {
            println!(
                "  {} must order {} triggered abilities:",
                state.player(prompt.player).name,
                triggers.len()
            );
            // Auto-order for now
            Some(Action::MakeChoice(Choice::ChooseOrder(
                triggers.iter().map(|t| t.source).collect(),
            )))
        }
        PromptKind::ChooseTargets { .. } => {
            // Auto-skip for now
            Some(Action::MakeChoice(Choice::ChooseTargets(vec![])))
        }
        PromptKind::CommanderZoneChoice {
            commander_name,
            original_destination,
            ..
        } => {
            println!(
                "  {} — {} would go to {:?}.",
                state.player(prompt.player).name,
                commander_name,
                original_destination
            );
            println!("  Send to command zone instead? (y/n)");
            loop {
                print!("  > ");
                io::stdout().flush().unwrap();
                let mut input = String::new();
                io::stdin().read_line(&mut input).unwrap();
                match input.trim().to_lowercase().as_str() {
                    "y" | "yes" => return Some(Action::MakeChoice(Choice::ChooseYesNo(true))),
                    "n" | "no" => return Some(Action::MakeChoice(Choice::ChooseYesNo(false))),
                    _ => println!("  Please enter y or n."),
                }
            }
        }
    }
}

fn inspect_card(state: &GameState, obj_id: GameObjectId) {
    let Some(obj) = state.object(obj_id) else {
        println!("  Object {} not found.", obj_id.0);
        return;
    };
    let Some(card) = state.card(obj.card_id) else {
        println!("  Card data not found for object {}.", obj_id.0);
        return;
    };

    println!("  ┌─────────────────────────────────────");
    println!("  │ {}", card.name);

    // Mana cost
    if !card.mana_cost.symbols.is_empty() {
        let cost_str: Vec<String> = card
            .mana_cost
            .symbols
            .iter()
            .map(|s| match s {
                mtg_types::mana::ManaSymbol::Colored(c) => match c {
                    mtg_types::color::Color::White => "{W}".to_string(),
                    mtg_types::color::Color::Blue => "{U}".to_string(),
                    mtg_types::color::Color::Black => "{B}".to_string(),
                    mtg_types::color::Color::Red => "{R}".to_string(),
                    mtg_types::color::Color::Green => "{G}".to_string(),
                },
                mtg_types::mana::ManaSymbol::Generic(n) => format!("{{{}}}", n),
                mtg_types::mana::ManaSymbol::Colorless(n) => format!("{{C{}}}", n),
                mtg_types::mana::ManaSymbol::X => "{X}".to_string(),
            })
            .collect();
        println!("  │ Cost: {}", cost_str.join(""));
    }

    // Type line
    let mut type_line = String::new();
    for st in &card.supertypes {
        type_line.push_str(&format!("{:?} ", st));
    }
    for ct in &card.card_types {
        type_line.push_str(&format!("{:?} ", ct));
    }
    if !card.subtypes.is_empty() {
        type_line.push_str("— ");
        type_line.push_str(&card.subtypes.join(" "));
    }
    println!("  │ {}", type_line.trim());

    // Oracle text
    if !card.oracle_text.is_empty() {
        println!("  │");
        for line in card.oracle_text.lines() {
            println!("  │ {}", line);
        }
    }

    // P/T or Loyalty
    if let (Some(p), Some(t)) = (card.power, card.toughness) {
        println!("  │ {}/{}", p, t);
    }
    if let Some(l) = card.loyalty {
        println!("  │ Loyalty: {}", l);
    }

    // Keywords
    if !card.keywords.is_empty() {
        let kws: Vec<String> = card.keywords.iter().map(|k| format!("{:?}", k)).collect();
        println!("  │ Keywords: {}", kws.join(", "));
    }

    // Effective stats (if on battlefield)
    if obj.zone == mtg_types::zone::Zone::Battlefield {
        if let Some(stats) = mtg_engine::effects::calculate_effective_stats(state, obj_id) {
            println!("  │");
            println!(
                "  │ Effective: {}/{} (controller: {})",
                stats.power,
                stats.toughness,
                state.player(stats.controller).name
            );
            if stats.keywords != card.keywords {
                let kws: Vec<String> = stats.keywords.iter().map(|k| format!("{:?}", k)).collect();
                println!("  │ Effective keywords: {}", kws.join(", "));
            }
        }
        if obj.tapped {
            println!("  │ (tapped)");
        }
        if obj.damage_marked > 0 {
            println!("  │ Damage marked: {}", obj.damage_marked);
        }
    }

    println!("  └─────────────────────────────────────");
}
