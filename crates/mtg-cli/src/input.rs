use std::io::{self, Write};

use mtg_engine::game::GameState;
use mtg_types::action::Action;
use mtg_types::object::GameObjectId;
use mtg_types::player::PlayerId;

pub fn get_player_action(state: &GameState, player_id: PlayerId) -> Action {
    let player = state.player(player_id);
    println!("  Actions available to {}:", player.name);
    println!("    [p] Pass priority");
    println!("    [q] Concede");

    if state.turn_phase.step.allows_sorcery_speed() && player.can_play_land() {
        let lands_in_hand: Vec<(GameObjectId, String)> = player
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
        for (id, name) in &lands_in_hand {
            println!("    [l {}] Play land: {}", id.0, name);
        }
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
        println!("  Invalid input. Try again.");
    }
}
