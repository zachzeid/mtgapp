use mtg_types::action::Action;
use mtg_types::error::GameError;
use mtg_types::object::GameObjectId;
use mtg_types::player::PlayerId;
use mtg_types::zone::Zone;

use crate::game::GameState;
use crate::priority;
use crate::sba;
use crate::zones;

pub fn apply_action(
    state: &GameState,
    player_id: PlayerId,
    action: &Action,
) -> Result<GameState, GameError> {
    if state.game_over {
        return Err(GameError::GameOver);
    }
    if state.players[player_id.0 as usize].has_lost {
        return Err(GameError::PlayerAlreadyLost(player_id));
    }

    let mut new_state = state.clone();

    match action {
        Action::PassPriority => handle_pass_priority(&mut new_state, player_id)?,
        Action::PlayLand(obj_id) => handle_play_land(&mut new_state, player_id, *obj_id)?,
        Action::Concede => handle_concede(&mut new_state, player_id)?,
        _ => return Err(GameError::IllegalAction(action.clone())),
    }

    // Check and apply state-based actions
    loop {
        let sbas = sba::check_state_based_actions(&new_state);
        if sbas.is_empty() {
            break;
        }
        apply_state_based_actions(&mut new_state, &sbas);
    }

    let alive = new_state.alive_players();
    if alive.len() <= 1 {
        new_state.game_over = true;
        if alive.len() == 1 {
            new_state.winner = Some(alive[0]);
        }
    }

    Ok(new_state)
}

fn handle_pass_priority(state: &mut GameState, player_id: PlayerId) -> Result<(), GameError> {
    let holder = state
        .priority_holder()
        .ok_or(GameError::NoPriority(player_id))?;
    if holder != player_id {
        return Err(GameError::NoPriority(player_id));
    }

    let all_passed = priority::pass_priority(state);

    if all_passed {
        if state.stack.is_empty() {
            let turn_over = priority::advance_step(state);
            if turn_over {
                priority::start_next_turn(state);
            }
        } else {
            state.stack.pop();
            priority::give_priority_to_active_player(state);
        }
    }

    Ok(())
}

fn handle_play_land(
    state: &mut GameState,
    player_id: PlayerId,
    obj_id: GameObjectId,
) -> Result<(), GameError> {
    let holder = state
        .priority_holder()
        .ok_or(GameError::NoPriority(player_id))?;
    if holder != player_id {
        return Err(GameError::NoPriority(player_id));
    }
    if !state.turn_phase.step.allows_sorcery_speed() {
        return Err(GameError::SorcerySpeedOnly);
    }
    let active = state.turn_order[state.active_player_index];
    if player_id != active {
        return Err(GameError::NotYourTurn(player_id));
    }
    if !state.stack.is_empty() {
        return Err(GameError::SorcerySpeedOnly);
    }

    let player = &state.players[player_id.0 as usize];
    if !player.can_play_land() {
        return Err(GameError::NoLandPlaysRemaining);
    }

    let obj = state
        .objects
        .get(&obj_id)
        .ok_or(GameError::ObjectNotFound(obj_id))?;
    if obj.zone != Zone::Hand {
        return Err(GameError::WrongZone(obj_id, Zone::Hand));
    }
    let card = state
        .card_registry
        .get(&obj.card_id)
        .ok_or(GameError::ObjectNotFound(obj_id))?;
    if !card.is_land() {
        return Err(GameError::IllegalAction(Action::PlayLand(obj_id)));
    }

    zones::move_object(state, obj_id, Zone::Battlefield)?;
    state.players[player_id.0 as usize].lands_played_this_turn += 1;
    priority::reset_passes(state);

    Ok(())
}

fn handle_concede(state: &mut GameState, player_id: PlayerId) -> Result<(), GameError> {
    state.players[player_id.0 as usize].has_lost = true;
    Ok(())
}

fn apply_state_based_actions(state: &mut GameState, sbas: &[sba::StateBasedAction]) {
    for sba_action in sbas {
        match sba_action {
            sba::StateBasedAction::PlayerLoses(pid, _) => {
                state.players[pid.0 as usize].has_lost = true;
            }
            sba::StateBasedAction::CreatureDies(obj_id, _) => {
                let _ = zones::move_object(state, *obj_id, Zone::Graveyard);
            }
            sba::StateBasedAction::CountersCancelOut(obj_id) => {
                sba::cancel_counters(state, *obj_id);
            }
            sba::StateBasedAction::TokenCeasesToExist(obj_id) => {
                state.objects.remove(obj_id);
            }
            sba::StateBasedAction::LegendaryRule(_, _, _) => {
                // Requires player choice — skip for now
            }
            sba::StateBasedAction::AuraFallsOff(obj_id) => {
                let _ = zones::move_object(state, *obj_id, Zone::Graveyard);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{new_game, GameConfig};
    use crate::turn::{Phase, Step, TurnPhase};
    use crate::zones::draw_opening_hands;
    use mtg_types::card::{Card, CardId, CardType, Supertype};
    use mtg_types::color::ColorSet;
    use mtg_types::format::FormatRules;
    use mtg_types::mana::ManaCost;
    use std::collections::HashMap;

    fn setup_game() -> GameState {
        let forest = Card {
            id: CardId(1),
            name: "Forest".to_string(),
            mana_cost: ManaCost::new(),
            supertypes: vec![Supertype::Basic],
            card_types: vec![CardType::Land],
            subtypes: vec!["Forest".to_string()],
            oracle_text: "{T}: Add {G}".to_string(),
            power: None,
            toughness: None,
            loyalty: None,
            color_identity: ColorSet::new(),
            keywords: vec![],
            abilities: vec![],
        };
        let mut registry = HashMap::new();
        registry.insert(CardId(1), forest);

        let deck = vec![CardId(1); 20];
        let config = GameConfig {
            format_rules: FormatRules::standard(),
            players: vec![
                ("Alice".to_string(), deck.clone()),
                ("Bob".to_string(), deck),
            ],
            commanders: vec![None, None],
            seed: 42,
        };

        let mut state = new_game(config, registry);
        draw_opening_hands(&mut state, 7).unwrap();

        state.turn_phase = TurnPhase {
            phase: Phase::PreCombatMain,
            step: Step::Main,
        };
        priority::give_priority_to_active_player(&mut state);
        state
    }

    #[test]
    fn test_play_land() {
        let state = setup_game();
        let land_id = state.players[0].hand[0];
        let new_state = apply_action(&state, PlayerId(0), &Action::PlayLand(land_id)).unwrap();
        assert!(new_state.players[0].hand.len() < state.players[0].hand.len());
        assert_eq!(new_state.players[0].lands_played_this_turn, 1);
        assert!(new_state.battlefield.len() > state.battlefield.len());
    }

    #[test]
    fn test_cannot_play_two_lands() {
        let state = setup_game();
        let land1 = state.players[0].hand[0];
        let state = apply_action(&state, PlayerId(0), &Action::PlayLand(land1)).unwrap();
        let land2 = state.players[0].hand[0];
        let result = apply_action(&state, PlayerId(0), &Action::PlayLand(land2));
        assert!(matches!(result, Err(GameError::NoLandPlaysRemaining)));
    }

    #[test]
    fn test_pass_priority() {
        let state = setup_game();
        let state = apply_action(&state, PlayerId(0), &Action::PassPriority).unwrap();
        assert_eq!(state.priority_holder(), Some(PlayerId(1)));
        let state = apply_action(&state, PlayerId(1), &Action::PassPriority).unwrap();
        assert_eq!(state.turn_phase.step, Step::BeginCombat);
    }

    #[test]
    fn test_concede() {
        let state = setup_game();
        let new_state = apply_action(&state, PlayerId(1), &Action::Concede).unwrap();
        assert!(new_state.players[1].has_lost);
        assert!(new_state.game_over);
        assert_eq!(new_state.winner, Some(PlayerId(0)));
    }

    #[test]
    fn test_wrong_player_no_priority() {
        let state = setup_game();
        let result = apply_action(&state, PlayerId(1), &Action::PassPriority);
        assert!(matches!(result, Err(GameError::NoPriority(_))));
    }

    #[test]
    fn test_game_over_rejects_actions() {
        let mut state = setup_game();
        state.game_over = true;
        let result = apply_action(&state, PlayerId(0), &Action::PassPriority);
        assert!(matches!(result, Err(GameError::GameOver)));
    }
}
