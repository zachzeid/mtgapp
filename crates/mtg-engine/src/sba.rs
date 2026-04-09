use mtg_types::object::{CounterType, GameObjectId};
use mtg_types::player::PlayerId;
use mtg_types::zone::Zone;

use crate::game::GameState;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StateBasedAction {
    PlayerLoses(PlayerId, SbaReason),
    CreatureDies(GameObjectId, SbaReason),
    LegendaryRule(PlayerId, String, Vec<GameObjectId>),
    CountersCancelOut(GameObjectId),
    TokenCeasesToExist(GameObjectId),
    AuraFallsOff(GameObjectId),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SbaReason {
    ZeroOrLessLife,
    TenPoisonCounters,
    DrewFromEmptyLibrary,
    ZeroOrLessToughness,
    LethalDamage,
    LegendaryRule,
}

pub fn check_state_based_actions(state: &GameState) -> Vec<StateBasedAction> {
    let mut actions = Vec::new();

    for player in &state.players {
        if player.has_lost {
            continue;
        }
        if player.life <= 0 {
            actions.push(StateBasedAction::PlayerLoses(
                player.id,
                SbaReason::ZeroOrLessLife,
            ));
        }
        if player.poison_counters >= 10 {
            actions.push(StateBasedAction::PlayerLoses(
                player.id,
                SbaReason::TenPoisonCounters,
            ));
        }
    }

    for &obj_id in &state.battlefield {
        let Some(obj) = state.objects.get(&obj_id) else {
            continue;
        };
        let Some(card) = state.card_registry.get(&obj.card_id) else {
            continue;
        };

        if !card.is_creature() {
            continue;
        }

        let base_toughness = card.toughness.unwrap_or(0);
        let counter_bonus = obj.counter_count(CounterType::PlusOnePlusOne) as i32
            - obj.counter_count(CounterType::MinusOneMinusOne) as i32;
        let effective_toughness = base_toughness + counter_bonus + obj.toughness_modifier;

        if effective_toughness <= 0 {
            actions.push(StateBasedAction::CreatureDies(
                obj_id,
                SbaReason::ZeroOrLessToughness,
            ));
            continue;
        }

        if obj.damage_marked >= effective_toughness as u32 {
            actions.push(StateBasedAction::CreatureDies(
                obj_id,
                SbaReason::LethalDamage,
            ));
        }
    }

    // Counter cancellation
    for &obj_id in &state.battlefield {
        let Some(obj) = state.objects.get(&obj_id) else {
            continue;
        };
        let plus = obj.counter_count(CounterType::PlusOnePlusOne);
        let minus = obj.counter_count(CounterType::MinusOneMinusOne);
        if plus > 0 && minus > 0 {
            actions.push(StateBasedAction::CountersCancelOut(obj_id));
        }
    }

    // Legendary rule
    check_legendary_rule(state, &mut actions);

    // Token cleanup
    for (obj_id, obj) in &state.objects {
        if obj.is_token && obj.zone != Zone::Battlefield {
            actions.push(StateBasedAction::TokenCeasesToExist(*obj_id));
        }
    }

    actions
}

fn check_legendary_rule(state: &GameState, actions: &mut Vec<StateBasedAction>) {
    let mut legendary_groups: std::collections::HashMap<(PlayerId, String), Vec<GameObjectId>> =
        std::collections::HashMap::new();

    for &obj_id in &state.battlefield {
        let Some(obj) = state.objects.get(&obj_id) else {
            continue;
        };
        let Some(card) = state.card_registry.get(&obj.card_id) else {
            continue;
        };
        if card.is_legendary() {
            legendary_groups
                .entry((obj.controller, card.name.clone()))
                .or_default()
                .push(obj_id);
        }
    }

    for ((controller, name), ids) in legendary_groups {
        if ids.len() > 1 {
            actions.push(StateBasedAction::LegendaryRule(controller, name, ids));
        }
    }
}

pub fn cancel_counters(state: &mut GameState, obj_id: GameObjectId) {
    if let Some(obj) = state.objects.get_mut(&obj_id) {
        let plus = obj.counter_count(CounterType::PlusOnePlusOne);
        let minus = obj.counter_count(CounterType::MinusOneMinusOne);
        let cancel = plus.min(minus);
        obj.remove_counters(CounterType::PlusOnePlusOne, cancel);
        obj.remove_counters(CounterType::MinusOneMinusOne, cancel);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{new_game, GameConfig};
    use mtg_types::card::{Card, CardId, CardType};
    use mtg_types::color::ColorSet;
    use mtg_types::format::FormatRules;
    use mtg_types::mana::ManaCost;
    use mtg_types::object::GameObject;
    use std::collections::HashMap;

    fn test_game_with_creatures() -> GameState {
        let bear = Card {
            id: CardId(1),
            name: "Grizzly Bears".to_string(),
            mana_cost: ManaCost::parse("{1}{G}").unwrap(),
            supertypes: vec![],
            card_types: vec![CardType::Creature],
            subtypes: vec!["Bear".to_string()],
            oracle_text: String::new(),
            power: Some(2),
            toughness: Some(2),
            loyalty: None,
            color_identity: ColorSet::new(),
            keywords: vec![],
            abilities: vec![],
        };
        let mut registry = HashMap::new();
        registry.insert(CardId(1), bear);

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
    fn test_sba_zero_life() {
        let mut state = test_game_with_creatures();
        state.players[0].life = 0;
        let sbas = check_state_based_actions(&state);
        assert!(sbas.iter().any(|s| matches!(
            s,
            StateBasedAction::PlayerLoses(PlayerId(0), SbaReason::ZeroOrLessLife)
        )));
    }

    #[test]
    fn test_sba_poison() {
        let mut state = test_game_with_creatures();
        state.players[0].poison_counters = 10;
        let sbas = check_state_based_actions(&state);
        assert!(sbas.iter().any(|s| matches!(
            s,
            StateBasedAction::PlayerLoses(PlayerId(0), SbaReason::TenPoisonCounters)
        )));
    }

    #[test]
    fn test_sba_lethal_damage() {
        let mut state = test_game_with_creatures();
        let obj_id = state.new_object_id();
        let mut obj = GameObject::new(obj_id, CardId(1), PlayerId(0), Zone::Battlefield);
        obj.damage_marked = 2;
        state.objects.insert(obj_id, obj);
        state.battlefield.push(obj_id);

        let sbas = check_state_based_actions(&state);
        assert!(sbas.iter().any(|s| matches!(s, StateBasedAction::CreatureDies(id, SbaReason::LethalDamage) if *id == obj_id)));
    }

    #[test]
    fn test_sba_zero_toughness() {
        let mut state = test_game_with_creatures();
        let obj_id = state.new_object_id();
        let mut obj = GameObject::new(obj_id, CardId(1), PlayerId(0), Zone::Battlefield);
        obj.add_counters(CounterType::MinusOneMinusOne, 2);
        state.objects.insert(obj_id, obj);
        state.battlefield.push(obj_id);

        let sbas = check_state_based_actions(&state);
        assert!(sbas.iter().any(|s| matches!(s, StateBasedAction::CreatureDies(id, SbaReason::ZeroOrLessToughness) if *id == obj_id)));
    }

    #[test]
    fn test_sba_counter_cancellation() {
        let mut state = test_game_with_creatures();
        let obj_id = state.new_object_id();
        let mut obj = GameObject::new(obj_id, CardId(1), PlayerId(0), Zone::Battlefield);
        obj.add_counters(CounterType::PlusOnePlusOne, 3);
        obj.add_counters(CounterType::MinusOneMinusOne, 2);
        state.objects.insert(obj_id, obj);
        state.battlefield.push(obj_id);

        let sbas = check_state_based_actions(&state);
        assert!(sbas
            .iter()
            .any(|s| matches!(s, StateBasedAction::CountersCancelOut(id) if *id == obj_id)));

        cancel_counters(&mut state, obj_id);
        let obj = state.objects.get(&obj_id).unwrap();
        assert_eq!(obj.counter_count(CounterType::PlusOnePlusOne), 1);
        assert_eq!(obj.counter_count(CounterType::MinusOneMinusOne), 0);
    }

    #[test]
    fn test_no_sbas_healthy_game() {
        let state = test_game_with_creatures();
        let sbas = check_state_based_actions(&state);
        assert!(sbas.is_empty());
    }
}
