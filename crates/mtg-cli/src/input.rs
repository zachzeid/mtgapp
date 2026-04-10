use std::io::{self, Write};

use mtg_engine::game::GameState;
use mtg_types::action::{Action, Choice, Target};
use mtg_types::object::GameObjectId;
use mtg_types::player::PlayerId;
use mtg_types::prompt::PromptKind;

pub fn get_player_action(state: &GameState, player_id: PlayerId) -> Action {
    // If there's a prompt, handle it
    if let Some(prompt) = &state.prompt {
        if prompt.player == player_id {
            return handle_prompt(state, prompt);
        }
    }

    let player = state.player(player_id);
    println!("  Actions available to {}:", player.name);
    println!("    [p] Pass priority");
    println!("    [q] Concede");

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

    // Show castable spells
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
            return Action::PassPriority;
        }
        if input == "q" {
            return Action::Concede;
        }
        if let Some(rest) = input.strip_prefix("l ") {
            if let Ok(id) = rest.trim().parse::<u64>() {
                return Action::PlayLand(GameObjectId(id));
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
                    return Action::CastSpell(GameObjectId(id), targets);
                }
            }
        }
        println!("  Invalid input. Try again.");
    }
}

fn handle_prompt(state: &GameState, prompt: &mtg_types::prompt::EnginePrompt) -> Action {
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
                    return Action::MakeChoice(Choice::ChooseCards(vec![GameObjectId(id)]));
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
            Action::MakeChoice(Choice::ChooseOrder(
                triggers.iter().map(|t| t.source).collect(),
            ))
        }
        PromptKind::ChooseTargets { .. } => {
            // Auto-skip for now
            Action::MakeChoice(Choice::ChooseTargets(vec![]))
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
                    "y" | "yes" => return Action::MakeChoice(Choice::ChooseYesNo(true)),
                    "n" | "no" => return Action::MakeChoice(Choice::ChooseYesNo(false)),
                    _ => println!("  Please enter y or n."),
                }
            }
        }
    }
}
