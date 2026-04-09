use mtg_types::ability::{AbilityDef, TriggerCondition};
use mtg_types::action::Target;
use mtg_types::event::GameEvent;
use mtg_types::object::GameObjectId;
use mtg_types::player::PlayerId;
use mtg_types::prompt::PendingTrigger;
use mtg_types::stack::{StackItem, StackItemKind};

use crate::game::GameState;

/// Check pending events against triggered abilities and collect matches.
pub fn check_triggers(state: &GameState) -> Vec<PendingTrigger> {
    let mut pending = Vec::new();

    for event in &state.pending_events {
        // Check permanents on the battlefield
        for &obj_id in &state.battlefield {
            let Some(obj) = state.objects.get(&obj_id) else {
                continue;
            };
            let Some(card) = state.card_registry.get(&obj.card_id) else {
                continue;
            };

            for ability_def in &card.abilities {
                if let AbilityDef::Triggered(triggered) = ability_def {
                    if trigger_matches(&triggered.trigger, event, obj_id, obj.controller) {
                        pending.push(PendingTrigger {
                            source: obj_id,
                            controller: obj.controller,
                            trigger: triggered.trigger.clone(),
                            effect: triggered.effect.clone(),
                            target_spec: triggered.target.clone(),
                        });
                    }
                }
            }
        }

        // Check graveyard for "dies" triggers
        if let GameEvent::ObjectDied { card_id, owner, .. } = event {
            if let Some(card) = state.card_registry.get(card_id) {
                for ability_def in &card.abilities {
                    if let AbilityDef::Triggered(triggered) = ability_def {
                        if matches!(triggered.trigger, TriggerCondition::Dies(_)) {
                            // Find the object in the graveyard
                            for &gy_obj_id in &state.players[owner.0 as usize].graveyard {
                                if let Some(gy_obj) = state.objects.get(&gy_obj_id) {
                                    if gy_obj.card_id == *card_id {
                                        pending.push(PendingTrigger {
                                            source: gy_obj_id,
                                            controller: *owner,
                                            trigger: triggered.trigger.clone(),
                                            effect: triggered.effect.clone(),
                                            target_spec: triggered.target.clone(),
                                        });
                                        break;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    pending
}

/// Check if a trigger condition matches a game event.
fn trigger_matches(
    trigger: &TriggerCondition,
    event: &GameEvent,
    source_id: GameObjectId,
    controller: PlayerId,
) -> bool {
    match (trigger, event) {
        (TriggerCondition::EntersBattlefield(_), GameEvent::ObjectEnteredBattlefield { .. }) => {
            true
        }
        (TriggerCondition::Dies(_), GameEvent::ObjectDied { .. }) => true,
        (
            TriggerCondition::DealsCombatDamage,
            GameEvent::DamageDealt {
                source, is_combat, ..
            },
        ) => *source == source_id && *is_combat,
        (TriggerCondition::DealsDamageToPlayer, GameEvent::DamageDealt { source, target, .. }) => {
            *source == source_id && matches!(target, Target::Player(_))
        }
        (TriggerCondition::CastSpell(_), GameEvent::SpellCast { .. }) => true,
        (TriggerCondition::DrawCard, GameEvent::CardDrawn { player }) => *player == controller,
        (TriggerCondition::GainLife, GameEvent::LifeGained { player, .. }) => *player == controller,
        (TriggerCondition::LoseLife, GameEvent::LifeLost { player, .. }) => *player == controller,
        _ => false,
    }
}

/// Put triggered abilities on the stack in APNAP order (rule 603.3b).
pub fn apnap_order_triggers(state: &mut GameState, triggers: Vec<PendingTrigger>) {
    if triggers.is_empty() {
        return;
    }

    let active_player = state.turn_order[state.active_player_index];
    let alive = state.alive_players();

    // Build APNAP order starting from active player
    let active_idx = alive.iter().position(|&p| p == active_player).unwrap_or(0);
    let mut apnap_order = Vec::new();
    for i in 0..alive.len() {
        apnap_order.push(alive[(active_idx + i) % alive.len()]);
    }

    // Put triggers on stack in APNAP order (active player's first = bottom)
    for player in &apnap_order {
        let player_triggers: Vec<&PendingTrigger> = triggers
            .iter()
            .filter(|t| t.controller == *player)
            .collect();

        // If player has 2+ triggers, they should choose order.
        // For now, put them in collection order (prompt support comes later).
        for trigger in player_triggers {
            push_trigger_to_stack(state, trigger);
        }
    }
}

fn push_trigger_to_stack(state: &mut GameState, trigger: &PendingTrigger) {
    let stack_id = state.new_stack_item_id();
    let item = StackItem {
        id: stack_id,
        kind: StackItemKind::TriggeredAbility {
            trigger: trigger.trigger.clone(),
            effect: trigger.effect.clone(),
        },
        controller: trigger.controller,
        targets: vec![],
        source: trigger.source,
    };
    state.stack.push(item);
}

/// Run the full post-resolution trigger check loop.
/// Called after each stack resolution.
pub fn post_resolution_trigger_loop(state: &mut GameState) {
    loop {
        let triggers = check_triggers(state);
        state.pending_events.clear();

        if triggers.is_empty() {
            break;
        }

        apnap_order_triggers(state, triggers);

        // SBA check after adding triggers
        loop {
            let sbas = crate::sba::check_state_based_actions(state);
            if sbas.is_empty() {
                break;
            }
            // Apply SBAs inline — same logic as action.rs
            for sba_action in &sbas {
                match sba_action {
                    crate::sba::StateBasedAction::PlayerLoses(pid, _) => {
                        state.players[pid.0 as usize].has_lost = true;
                    }
                    crate::sba::StateBasedAction::CreatureDies(obj_id, _) => {
                        if let Some(obj) = state.objects.get(obj_id) {
                            let card_id = obj.card_id;
                            let owner = obj.owner;
                            state
                                .pending_events
                                .push(mtg_types::event::GameEvent::ObjectDied {
                                    object_id: *obj_id,
                                    card_id,
                                    owner,
                                });
                        }
                        let _ = crate::zones::move_object(
                            state,
                            *obj_id,
                            mtg_types::zone::Zone::Graveyard,
                        );
                    }
                    crate::sba::StateBasedAction::CountersCancelOut(obj_id) => {
                        crate::sba::cancel_counters(state, *obj_id);
                    }
                    crate::sba::StateBasedAction::TokenCeasesToExist(obj_id) => {
                        state.objects.remove(obj_id);
                    }
                    crate::sba::StateBasedAction::LegendaryRule(controller, name, options) => {
                        state.prompt = Some(mtg_types::prompt::EnginePrompt {
                            player: *controller,
                            kind: mtg_types::prompt::PromptKind::LegendaryChoice {
                                name: name.clone(),
                                options: options.clone(),
                            },
                        });
                    }
                    crate::sba::StateBasedAction::AuraFallsOff(obj_id) => {
                        let _ = crate::zones::move_object(
                            state,
                            *obj_id,
                            mtg_types::zone::Zone::Graveyard,
                        );
                    }
                }
            }
        }

        if state.pending_events.is_empty() {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{new_game, GameConfig};
    use mtg_types::ability::{AbilityDef, CardFilter, TriggeredAbility};
    use mtg_types::card::{Card, CardId, CardType};
    use mtg_types::color::ColorSet;
    use mtg_types::effect::{Effect, PlayerRef};
    use mtg_types::format::FormatRules;
    use mtg_types::mana::ManaCost;
    use mtg_types::object::GameObject;
    use mtg_types::zone::Zone;
    use std::collections::HashMap;

    fn game_with_etb_creature() -> (GameState, GameObjectId) {
        let etb_creature = Card {
            id: CardId(50),
            name: "Elvish Visionary".to_string(),
            mana_cost: ManaCost::parse("{1}{G}").unwrap(),
            supertypes: vec![],
            card_types: vec![CardType::Creature],
            subtypes: vec![],
            oracle_text: "When ~ enters the battlefield, draw a card.".to_string(),
            power: Some(1),
            toughness: Some(1),
            loyalty: None,
            color_identity: ColorSet::new(),
            keywords: vec![],
            abilities: vec![AbilityDef::Triggered(TriggeredAbility {
                trigger: TriggerCondition::EntersBattlefield(CardFilter {
                    card_type: None,
                    color: None,
                    controller: None,
                    min_power: None,
                    max_cmc: None,
                }),
                effect: Effect::DrawCards {
                    player: PlayerRef::Controller,
                    count: 1,
                },
                target: None,
            })],
        };
        let filler = Card {
            id: CardId(999),
            name: "Land".to_string(),
            mana_cost: ManaCost::new(),
            supertypes: vec![],
            card_types: vec![CardType::Land],
            subtypes: vec![],
            oracle_text: String::new(),
            power: None,
            toughness: None,
            loyalty: None,
            color_identity: ColorSet::new(),
            keywords: vec![],
            abilities: vec![],
        };

        let mut registry = HashMap::new();
        registry.insert(CardId(50), etb_creature);
        registry.insert(CardId(999), filler);

        let deck = vec![CardId(999); 20];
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

        let obj_id = state.new_object_id();
        let obj = GameObject::new(obj_id, CardId(50), PlayerId(0), Zone::Battlefield);
        state.objects.insert(obj_id, obj);
        state.battlefield.push(obj_id);

        state
            .pending_events
            .push(GameEvent::ObjectEnteredBattlefield {
                object_id: obj_id,
                controller: PlayerId(0),
            });

        (state, obj_id)
    }

    #[test]
    fn test_etb_trigger_detected() {
        let (state, _) = game_with_etb_creature();
        let triggers = check_triggers(&state);
        assert!(!triggers.is_empty());
        assert_eq!(triggers[0].controller, PlayerId(0));
    }

    #[test]
    fn test_triggers_put_on_stack() {
        let (mut state, _) = game_with_etb_creature();
        let triggers = check_triggers(&state);
        state.pending_events.clear();
        apnap_order_triggers(&mut state, triggers);
        assert_eq!(state.stack.len(), 1);
        assert!(matches!(
            state.stack[0].kind,
            StackItemKind::TriggeredAbility { .. }
        ));
    }

    #[test]
    fn test_no_triggers_when_no_events() {
        let (mut state, _) = game_with_etb_creature();
        state.pending_events.clear();
        let triggers = check_triggers(&state);
        assert!(triggers.is_empty());
    }
}
