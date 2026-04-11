use crate::game::{GameState, PriorityState};

pub fn give_priority_to_active_player(state: &mut GameState) {
    let active = state.turn_order[state.active_player_index];
    state.priority = Some(PriorityState {
        holder: active,
        consecutive_passes: 0,
    });
}

pub fn pass_priority(state: &mut GameState) -> bool {
    let alive = state.alive_players();
    let num_alive = alive.len() as u8;

    // Extract current holder and increment passes
    let current_holder = match state.priority {
        Some(ref mut priority) => {
            priority.consecutive_passes += 1;
            if priority.consecutive_passes >= num_alive {
                return true;
            }
            priority.holder
        }
        None => return false,
    };

    // Now state.priority is no longer mutably borrowed, safe to call next_player_after
    if let Some(next) = state.next_player_after(current_holder) {
        if let Some(ref mut priority) = state.priority {
            priority.holder = next;
        }
    }

    false
}

pub fn reset_passes(state: &mut GameState) {
    if let Some(ref mut priority) = state.priority {
        priority.consecutive_passes = 0;
    }
}

pub fn advance_step(state: &mut GameState) -> bool {
    if let Some(next) = state.turn_phase.next() {
        state.turn_phase = next;
        state.priority = None;

        match next.step {
            crate::turn::Step::Untap => {
                crate::turn_actions::execute_untap_step(state);
                // Untap has no priority — immediately advance again
                return advance_step(state);
            }
            crate::turn::Step::Draw => {
                crate::turn_actions::execute_draw_step(state);
                give_priority_to_active_player(state);
            }
            crate::turn::Step::Cleanup => {
                crate::effects::cleanup_end_of_turn_effects(state);
                // Clear damage on all creatures
                for &obj_id in &state.battlefield.clone() {
                    if let Some(obj) = state.objects.get_mut(&obj_id) {
                        obj.damage_marked = 0;
                    }
                }
                return true; // turn is done
            }
            crate::turn::Step::CombatDamage => {
                // Check if we should do FirstStrikeDamage first
                if let Some(ref combat) = state.combat_state {
                    let has_first_strike = combat.attackers.iter().any(|&(id, _)| {
                        crate::effects::calculate_effective_stats(state, id).is_some_and(|s| {
                            s.keywords
                                .contains(&mtg_types::ability::KeywordAbility::FirstStrike)
                                || s.keywords
                                    .contains(&mtg_types::ability::KeywordAbility::DoubleStrike)
                        })
                    }) || combat.blockers.iter().any(|&(id, _)| {
                        crate::effects::calculate_effective_stats(state, id).is_some_and(|s| {
                            s.keywords
                                .contains(&mtg_types::ability::KeywordAbility::FirstStrike)
                                || s.keywords
                                    .contains(&mtg_types::ability::KeywordAbility::DoubleStrike)
                        })
                    });

                    if has_first_strike {
                        // Redirect to FirstStrikeDamage instead
                        state.turn_phase = crate::turn::TurnPhase {
                            phase: crate::turn::Phase::Combat,
                            step: crate::turn::Step::FirstStrikeDamage,
                        };
                        give_priority_to_active_player(state);
                        return false;
                    }
                }
                give_priority_to_active_player(state);
            }
            crate::turn::Step::EndCombat => {
                state.combat_state = None;
                give_priority_to_active_player(state);
            }
            _ => {
                if next.step.has_priority() {
                    give_priority_to_active_player(state);
                }
            }
        }

        false
    } else {
        true
    }
}

pub fn start_next_turn(state: &mut GameState) {
    let alive = state.alive_players();
    if alive.len() <= 1 {
        state.game_over = true;
        if alive.len() == 1 {
            state.winner = Some(alive[0]);
        }
        return;
    }

    loop {
        state.active_player_index = (state.active_player_index + 1) % state.turn_order.len();
        let next_player = state.turn_order[state.active_player_index];
        if !state.players[next_player.0 as usize].has_lost {
            break;
        }
    }

    state.turn_number += 1;
    state.turn_phase = crate::turn::TurnPhase::beginning_of_turn();
    state.priority = None;

    let active_id = state.turn_order[state.active_player_index];
    let active = &mut state.players[active_id.0 as usize];
    active.lands_played_this_turn = 0;
    active.has_drawn_this_turn = false;
    active.mana_pool = mtg_types::mana::ManaPool::new();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{new_game, GameConfig};
    use crate::turn::Step;
    use mtg_types::card::{Card, CardId, CardType, Supertype};
    use mtg_types::color::ColorSet;
    use mtg_types::format::FormatRules;
    use mtg_types::mana::ManaCost;
    use mtg_types::player::PlayerId;
    use std::collections::HashMap;

    fn test_game() -> GameState {
        let forest = Card {
            id: CardId(1),
            name: "Forest".to_string(),
            mana_cost: ManaCost::new(),
            supertypes: vec![Supertype::Basic],
            card_types: vec![CardType::Land],
            subtypes: vec!["Forest".to_string()],
            oracle_text: String::new(),
            power: None,
            toughness: None,
            loyalty: None,
            color_identity: ColorSet::new(),
            keywords: vec![],
            abilities: vec![],
        };

        let mut registry = HashMap::new();
        registry.insert(CardId(1), forest);

        let deck = vec![CardId(1); 10];
        let config = GameConfig {
            format_rules: FormatRules::standard(),
            players: vec![
                ("Alice".to_string(), deck.clone()),
                ("Bob".to_string(), deck),
            ],
            commanders: vec![None, None],
            seed: 42,
        };

        new_game(config, registry)
    }

    #[test]
    fn test_give_priority_to_active_player() {
        let mut state = test_game();
        give_priority_to_active_player(&mut state);
        assert_eq!(state.priority_holder(), Some(PlayerId(0)));
    }

    #[test]
    fn test_pass_priority_two_player() {
        let mut state = test_game();
        give_priority_to_active_player(&mut state);

        let all_passed = pass_priority(&mut state);
        assert!(!all_passed);
        assert_eq!(state.priority_holder(), Some(PlayerId(1)));

        let all_passed = pass_priority(&mut state);
        assert!(all_passed);
    }

    #[test]
    fn test_reset_passes() {
        let mut state = test_game();
        give_priority_to_active_player(&mut state);

        pass_priority(&mut state);
        reset_passes(&mut state);

        let all_passed = pass_priority(&mut state);
        assert!(!all_passed);
    }

    #[test]
    fn test_advance_step() {
        let mut state = test_game();
        let turn_over = advance_step(&mut state);
        assert!(!turn_over);
        assert_eq!(state.turn_phase.step, Step::Upkeep);
        assert!(state.priority.is_some());
    }

    #[test]
    fn test_start_next_turn() {
        let mut state = test_game();
        assert_eq!(state.active_player().id, PlayerId(0));
        assert_eq!(state.turn_number, 1);

        start_next_turn(&mut state);
        assert_eq!(state.active_player().id, PlayerId(1));
        assert_eq!(state.turn_number, 2);
    }

    #[test]
    fn test_game_over_on_elimination() {
        let mut state = test_game();
        state.players[1].has_lost = true;
        start_next_turn(&mut state);
        assert!(state.game_over);
        assert_eq!(state.winner, Some(PlayerId(0)));
    }
}
