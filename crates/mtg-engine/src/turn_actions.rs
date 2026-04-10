use crate::game::GameState;

/// Execute the Untap step for the active player.
///
/// - Untaps all permanents controlled by the active player
/// - Clears summoning sickness for all creatures controlled by the active player
/// - Empties mana pools for all players
pub fn execute_untap_step(state: &mut GameState) {
    let active_id = state.turn_order[state.active_player_index];

    // Collect IDs of permanents controlled by the active player
    let controlled: Vec<_> = state
        .battlefield
        .iter()
        .copied()
        .filter(|&obj_id| {
            state
                .objects
                .get(&obj_id)
                .map(|o| o.controller == active_id)
                .unwrap_or(false)
        })
        .collect();

    for obj_id in controlled {
        if let Some(obj) = state.objects.get_mut(&obj_id) {
            obj.tapped = false;
            obj.summoning_sick = false;
        }
    }

    // Empty mana pools for all players
    for player in &mut state.players {
        player.mana_pool = mtg_types::mana::ManaPool::new();
    }
}

/// Execute the Draw step for the active player.
///
/// Draws a card for the active player, unless the skip-first-draw rule applies:
/// skip when `turn_number == 1`, exactly 2 players, and the active player is player index 0
/// (the first player in turn order).
pub fn execute_draw_step(state: &mut GameState) {
    let active_id = state.turn_order[state.active_player_index];

    let is_first_turn = state.turn_number == 1;
    let is_two_player = state.players.len() == 2;
    let is_first_player = state.active_player_index == 0;

    let skip_draw = is_first_turn && is_two_player && is_first_player;

    if !skip_draw {
        let _ = crate::zones::draw_card(state, active_id);
    }

    state.players[active_id.0 as usize].has_drawn_this_turn = true;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{new_game, GameConfig};
    use mtg_types::card::{Card, CardId, CardType, Supertype};
    use mtg_types::color::ColorSet;
    use mtg_types::format::FormatRules;
    use mtg_types::mana::ManaCost;
    use mtg_types::player::PlayerId;
    use mtg_types::zone::Zone;
    use std::collections::HashMap;

    fn make_forest() -> Card {
        Card {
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
        }
    }

    fn test_game() -> GameState {
        let forest = make_forest();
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
        new_game(config, registry)
    }

    /// Helper: put a land on the battlefield for a given controller (tapped, summoning sick).
    fn put_permanent(state: &mut GameState, controller: PlayerId) {
        let lib_top = state.players[controller.0 as usize].library[0];
        let new_id = crate::zones::move_object(state, lib_top, Zone::Battlefield).unwrap();
        // manually mark as tapped & summoning sick so we can assert changes
        let obj = state.objects.get_mut(&new_id).unwrap();
        obj.tapped = true;
        obj.summoning_sick = true;
        obj.controller = controller;
    }

    // Test 1: Untap step untaps permanents controlled by active player
    #[test]
    fn test_untap_step_untaps_active_player_permanents() {
        let mut state = test_game();
        put_permanent(&mut state, PlayerId(0)); // active player

        execute_untap_step(&mut state);

        // All permanents for active player should be untapped and not summoning sick
        for &obj_id in &state.battlefield {
            let obj = state.objects.get(&obj_id).unwrap();
            if obj.controller == PlayerId(0) {
                assert!(!obj.tapped, "permanent should be untapped");
                assert!(!obj.summoning_sick, "summoning sickness should be cleared");
            }
        }
    }

    // Test 2: Untap step does NOT untap permanents controlled by non-active player
    #[test]
    fn test_untap_step_only_active_player_untapped() {
        let mut state = test_game();
        put_permanent(&mut state, PlayerId(1)); // non-active player

        execute_untap_step(&mut state);

        // Bob's permanent should remain tapped and summoning sick
        for &obj_id in &state.battlefield {
            let obj = state.objects.get(&obj_id).unwrap();
            if obj.controller == PlayerId(1) {
                assert!(
                    obj.tapped,
                    "non-active player permanent should remain tapped"
                );
                assert!(
                    obj.summoning_sick,
                    "non-active player summoning sickness should be unchanged"
                );
            }
        }
    }

    // Test 3: Draw step draws a card for the active player
    #[test]
    fn test_draw_step_draws_card() {
        let mut state = test_game();
        let initial_hand = state.players[0].hand.len();
        let initial_lib = state.players[0].library.len();

        // Turn 2 so no skip applies
        state.turn_number = 2;

        execute_draw_step(&mut state);

        assert_eq!(state.players[0].hand.len(), initial_hand + 1);
        assert_eq!(state.players[0].library.len(), initial_lib - 1);
        assert!(state.players[0].has_drawn_this_turn);
    }

    // Test 4: Skip first-turn draw for first player in a 2-player game
    #[test]
    fn test_skip_first_turn_draw_two_player() {
        let mut state = test_game();
        // Turn 1, 2-player, active_player_index == 0 → skip draw
        assert_eq!(state.turn_number, 1);
        assert_eq!(state.active_player_index, 0);
        assert_eq!(state.players.len(), 2);

        let initial_hand = state.players[0].hand.len();

        execute_draw_step(&mut state);

        // Hand size unchanged, but has_drawn_this_turn should still be set
        assert_eq!(
            state.players[0].hand.len(),
            initial_hand,
            "first player should not draw on turn 1"
        );
        assert!(state.players[0].has_drawn_this_turn);
    }

    // Test 5: Second player (index 1) is NOT skipped on turn 1
    #[test]
    fn test_no_skip_for_second_player_turn_1() {
        let mut state = test_game();
        state.active_player_index = 1; // Bob's turn
        assert_eq!(state.turn_number, 1);
        assert_eq!(state.players.len(), 2);

        let initial_hand = state.players[1].hand.len();

        execute_draw_step(&mut state);

        assert_eq!(
            state.players[1].hand.len(),
            initial_hand + 1,
            "second player should draw on turn 1"
        );
        assert!(state.players[1].has_drawn_this_turn);
    }
}
