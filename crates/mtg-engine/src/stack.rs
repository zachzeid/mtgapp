use mtg_types::ability::{AbilityDef, ActivatedAbility};
use mtg_types::action::Target;
use mtg_types::effect::Effect;
use mtg_types::error::GameError;
use mtg_types::event::GameEvent;
use mtg_types::mana::{ManaCost, ManaSymbol};
use mtg_types::object::GameObjectId;
use mtg_types::player::PlayerId;
use mtg_types::stack::{StackItem, StackItemKind};
use mtg_types::zone::Zone;

use crate::game::GameState;
use crate::resolve::ResolutionContext;

/// Cast a spell from hand or command zone onto the stack.
pub fn cast_spell(
    state: &mut GameState,
    player_id: PlayerId,
    obj_id: GameObjectId,
    targets: Vec<Target>,
) -> Result<(), GameError> {
    // 1. Validate priority
    if state.priority_holder() != Some(player_id) {
        return Err(GameError::NoPriority(player_id));
    }

    // 2. Check no pending prompt
    if state.has_prompt() {
        return Err(GameError::ChoiceRequired(
            player_id,
            "pending choice must be resolved first".to_string(),
        ));
    }

    // 3. Get object and validate zone (Hand or Command)
    let (card_id, from_command, controller) = {
        let obj = state
            .object(obj_id)
            .ok_or(GameError::ObjectNotFound(obj_id))?;
        let zone = obj.zone;
        if zone != Zone::Hand && zone != Zone::Command {
            return Err(GameError::WrongZone(obj_id, zone));
        }
        (obj.card_id, zone == Zone::Command, obj.controller)
    };

    let card = state
        .card(card_id)
        .ok_or(GameError::NotYetImplemented(format!(
            "card {card_id:?} not in registry"
        )))?
        .clone();

    // 4. Validate timing
    let is_instant_speed = card.has_flash();
    let is_sorcery_speed_only = !is_instant_speed && !card.is_instant();

    if is_sorcery_speed_only {
        let active_player = state.turn_order[state.active_player_index];
        let is_main_phase = state.turn_phase.step.allows_sorcery_speed();
        let stack_empty = state.stack.is_empty();
        let is_active = controller == active_player;

        if !is_main_phase || !stack_empty || !is_active {
            return Err(GameError::SorcerySpeedOnly);
        }
    }

    // 5. Validate targets (basic check)
    // We rely on the caller to provide correct targets; detailed validation would go here.

    // 6. Calculate mana cost with commander tax
    let times_cast = if from_command {
        state
            .object(obj_id)
            .map(|o| o.times_cast_from_command)
            .unwrap_or(0)
    } else {
        0
    };

    let effective_cost = if from_command && times_cast > 0 {
        apply_commander_tax(&card.mana_cost, times_cast)
    } else {
        card.mana_cost.clone()
    };

    // 7. Apply cost reductions from continuous effects (e.g., Ruby Medallion)
    let mut effective_cost = effective_cost;
    let reduction = crate::effects::calculate_cost_reduction(state, player_id, &card);
    if reduction > 0 {
        crate::effects::reduce_generic_cost(&mut effective_cost, reduction);
    }

    // 8. Pay mana cost
    crate::mana::pay_mana_cost(state, player_id, &effective_cost)?;

    // 9. Move card to Stack zone
    let new_obj_id = crate::zones::move_object(state, obj_id, Zone::Stack)?;

    // 10. If from command zone, increment times_cast_from_command
    if from_command {
        if let Some(obj) = state.object_mut(new_obj_id) {
            obj.times_cast_from_command += 1;
        }
    }

    // 11. Extract spell effect
    let spell_effect = extract_spell_effect(&card);

    // 12. Push StackItem::Spell
    let stack_item_id = state.new_stack_item_id();
    let stack_item = StackItem {
        id: stack_item_id,
        kind: StackItemKind::Spell {
            object_id: new_obj_id,
            effect: spell_effect,
        },
        controller: player_id,
        targets,
        source: new_obj_id,
    };
    state.stack.push(stack_item);

    // 13. Emit SpellCast event
    state.pending_events.push(GameEvent::SpellCast {
        object_id: new_obj_id,
        controller: player_id,
    });

    // 14. Reset priority passes
    crate::priority::reset_passes(state);

    Ok(())
}

/// Activate an ability of a permanent on the battlefield.
pub fn activate_ability(
    state: &mut GameState,
    player_id: PlayerId,
    obj_id: GameObjectId,
    ability_index: usize,
    targets: Vec<Target>,
) -> Result<(), GameError> {
    // 1. Validate priority, no prompt
    if state.priority_holder() != Some(player_id) {
        return Err(GameError::NoPriority(player_id));
    }
    if state.has_prompt() {
        return Err(GameError::ChoiceRequired(
            player_id,
            "pending choice must be resolved first".to_string(),
        ));
    }

    // 2. Get object (must be on battlefield)
    let (card_id, controller) = {
        let obj = state
            .object(obj_id)
            .ok_or(GameError::ObjectNotFound(obj_id))?;
        if obj.zone != Zone::Battlefield {
            return Err(GameError::WrongZone(obj_id, obj.zone));
        }
        (obj.card_id, obj.controller)
    };

    // Find ability at index (must be AbilityDef::Activated)
    let ability: ActivatedAbility = {
        let card = state
            .card(card_id)
            .ok_or(GameError::NotYetImplemented(format!(
                "card {card_id:?} not in registry"
            )))?;
        match card.abilities.get(ability_index) {
            Some(AbilityDef::Activated(a)) => a.clone(),
            Some(_) => {
                return Err(GameError::NotYetImplemented(
                    "only activated abilities can be activated".to_string(),
                ))
            }
            None => {
                return Err(GameError::NotYetImplemented(format!(
                    "no ability at index {ability_index}"
                )))
            }
        }
    };

    // 3. If effect is AddMana → mana ability: resolve immediately (no stack)
    let is_mana_ability = matches!(ability.effect, Effect::AddMana { .. });

    if is_mana_ability {
        // Pay tap cost if needed — mana abilities are exempt from summoning sickness (rule 605.3)
        if ability.tap_cost {
            let obj = state
                .object_mut(obj_id)
                .ok_or(GameError::ObjectNotFound(obj_id))?;
            if obj.tapped {
                return Err(GameError::AlreadyTapped);
            }
            obj.tapped = true;
            state
                .pending_events
                .push(GameEvent::ObjectTapped { object_id: obj_id });
        }
        // Pay mana cost
        crate::mana::pay_mana_cost(state, player_id, &ability.mana_cost)?;

        // Resolve immediately
        let ctx = ResolutionContext::new(obj_id, controller);
        crate::resolve::resolve_effect(state, &ctx, &targets, &ability.effect)?;
        return Ok(());
    }

    // 4. Pay costs (tap + mana) for non-mana abilities
    if ability.tap_cost {
        // Check summoning sickness — only affects creatures (rule 302.6)
        let obj = state
            .object(obj_id)
            .ok_or(GameError::ObjectNotFound(obj_id))?;
        if obj.tapped {
            return Err(GameError::AlreadyTapped);
        }
        if obj.summoning_sick {
            let is_creature = state
                .card_registry
                .get(&obj.card_id)
                .is_some_and(|c| c.is_creature());
            if is_creature {
                return Err(GameError::SummoningSickness);
            }
        }
        // Now mutably borrow to tap
        let obj = state
            .object_mut(obj_id)
            .ok_or(GameError::ObjectNotFound(obj_id))?;
        obj.tapped = true;
        state
            .pending_events
            .push(GameEvent::ObjectTapped { object_id: obj_id });
    }
    crate::mana::pay_mana_cost(state, player_id, &ability.mana_cost)?;

    // 5. Push StackItem::ActivatedAbility
    let stack_item_id = state.new_stack_item_id();
    let stack_item = StackItem {
        id: stack_item_id,
        kind: StackItemKind::ActivatedAbility {
            ability_index,
            effect: ability.effect,
        },
        controller: player_id,
        targets,
        source: obj_id,
    };
    state.stack.push(stack_item);

    // 6. Emit AbilityActivated event
    state.pending_events.push(GameEvent::AbilityActivated {
        source: obj_id,
        controller: player_id,
    });

    // 7. Reset priority passes
    crate::priority::reset_passes(state);

    Ok(())
}

/// Resolve the top item of the stack.
pub fn resolve_top_of_stack(state: &mut GameState) -> Result<(), GameError> {
    // 1. Pop top StackItem
    let item = state
        .stack
        .pop()
        .ok_or(GameError::NotYetImplemented("stack is empty".to_string()))?;

    let controller = item.controller;
    let targets = item.targets.clone();
    let ctx = ResolutionContext::new(item.source, controller);
    let effect = item.effect().clone();

    // 2. Execute effect
    match &item.kind {
        StackItemKind::Spell {
            object_id,
            effect: _spell_effect,
        } => {
            let obj_id = *object_id;

            // Determine if this is a permanent spell or instant/sorcery
            // by checking the card type — NOT the effect value.
            // Imported cards may have empty abilities (NoEffect) but still
            // need to go to the correct zone.
            let is_permanent = state
                .objects
                .get(&obj_id)
                .and_then(|obj| state.card_registry.get(&obj.card_id))
                .map(|card| !card.is_instant() && !card.is_sorcery())
                .unwrap_or(false);

            // Always try to resolve the effect (even NoEffect is safe)
            crate::resolve::resolve_effect(state, &ctx, &targets, &effect)?;

            if is_permanent {
                // Permanent spell (creature, enchantment, artifact, etc.): move to battlefield
                if state.objects.contains_key(&obj_id) {
                    let new_id = crate::zones::move_object(state, obj_id, Zone::Battlefield)?;
                    crate::effects::register_static_effects(state, new_id);
                    crate::replacement::apply_etb_modifications(state, new_id);
                    state
                        .pending_events
                        .push(GameEvent::ObjectEnteredBattlefield {
                            object_id: new_id,
                            controller,
                        });
                }
            } else {
                // Instant/sorcery: move to graveyard after resolving
                if state.objects.contains_key(&obj_id) {
                    crate::zones::move_object(state, obj_id, Zone::Graveyard)?;
                }
            }
        }
        StackItemKind::ActivatedAbility { .. } | StackItemKind::TriggeredAbility { .. } => {
            crate::resolve::resolve_effect(state, &ctx, &targets, &effect)?;
        }
    }

    Ok(())
}

/// Apply commander tax: add {2} to cost per prior cast from command zone.
fn apply_commander_tax(base_cost: &ManaCost, times_cast: u32) -> ManaCost {
    let tax = times_cast * 2;
    let mut symbols = base_cost.symbols.clone();
    if tax > 0 {
        symbols.push(ManaSymbol::Generic(tax));
    }
    ManaCost { symbols }
}

/// Extract the primary effect for a spell card.
/// Instants/sorceries use the first activated ability's effect.
/// Permanents (creatures, enchantments, etc.) use NoEffect (ETB handled separately).
fn extract_spell_effect(card: &mtg_types::card::Card) -> Effect {
    if card.is_instant() || card.is_sorcery() {
        // Look for a triggered or activated ability with an effect
        for ability in &card.abilities {
            match ability {
                AbilityDef::Activated(a) => return a.effect.clone(),
                AbilityDef::Triggered(t) => return t.effect.clone(),
                _ => {}
            }
        }
        Effect::NoEffect
    } else {
        // Permanents enter the battlefield; no spell effect to resolve.
        Effect::NoEffect
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{new_game, GameConfig, PriorityState};
    use crate::turn::{Phase, Step, TurnPhase};
    use mtg_types::card::{Card, CardId, CardType, Supertype};
    use mtg_types::color::ColorSet;
    use mtg_types::format::FormatRules;
    use mtg_types::mana::ManaCost;
    use std::collections::HashMap;

    fn make_creature_card(id: u64) -> Card {
        Card {
            id: CardId(id),
            name: format!("Bear{id}"),
            mana_cost: ManaCost::parse("{1}{G}").unwrap(),
            supertypes: vec![],
            card_types: vec![CardType::Creature],
            subtypes: vec![],
            oracle_text: String::new(),
            power: Some(2),
            toughness: Some(2),
            loyalty: None,
            color_identity: ColorSet::new(),
            keywords: vec![],
            abilities: vec![],
        }
    }

    fn make_instant_card(id: u64) -> Card {
        use mtg_types::ability::TargetSpec;
        use mtg_types::effect::{DamageAmount, TargetRef};
        Card {
            id: CardId(id),
            name: format!("Bolt{id}"),
            mana_cost: ManaCost::parse("{R}").unwrap(),
            supertypes: vec![],
            card_types: vec![CardType::Instant],
            subtypes: vec![],
            oracle_text: "Deal 3 damage to any target.".to_string(),
            power: None,
            toughness: None,
            loyalty: None,
            color_identity: ColorSet::new(),
            keywords: vec![],
            abilities: vec![AbilityDef::Activated(
                mtg_types::ability::ActivatedAbility {
                    mana_cost: ManaCost::new(),
                    tap_cost: false,
                    additional_costs: vec![],
                    effect: Effect::Damage {
                        amount: DamageAmount::Fixed(3),
                        target: TargetRef::Chosen(0),
                    },
                    target: Some(TargetSpec::AnyTarget),
                },
            )],
        }
    }

    fn base_game(cards: Vec<(CardId, Card)>) -> GameState {
        let land = Card {
            id: CardId(1),
            name: "Forest".to_string(),
            mana_cost: ManaCost::new(),
            supertypes: vec![Supertype::Basic],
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
        let mut registry: HashMap<CardId, Card> = HashMap::new();
        registry.insert(CardId(1), land);
        for (id, card) in cards {
            registry.insert(id, card);
        }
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

    fn set_main_phase_priority(state: &mut GameState) {
        state.turn_phase = TurnPhase {
            phase: Phase::PreCombatMain,
            step: Step::Main,
        };
        state.priority = Some(PriorityState {
            holder: PlayerId(0),
            consecutive_passes: 0,
        });
    }

    fn put_card_in_hand(
        state: &mut GameState,
        card_id: CardId,
        player_id: PlayerId,
    ) -> GameObjectId {
        let obj_id = state.new_object_id();
        let obj = mtg_types::object::GameObject::new(obj_id, card_id, player_id, Zone::Hand);
        state.objects.insert(obj_id, obj);
        state.players[player_id.0 as usize].hand.push(obj_id);
        obj_id
    }

    #[test]
    fn test_cast_creature_goes_on_stack() {
        let creature = make_creature_card(10);
        let mut state = base_game(vec![(CardId(10), creature)]);
        set_main_phase_priority(&mut state);

        // Give player green mana
        state.players[0].mana_pool.green = 1;
        state.players[0].mana_pool.colorless = 1;

        let obj_id = put_card_in_hand(&mut state, CardId(10), PlayerId(0));
        let result = cast_spell(&mut state, PlayerId(0), obj_id, vec![]);

        assert!(result.is_ok(), "cast_spell failed: {result:?}");
        assert_eq!(state.stack.len(), 1);
        assert!(matches!(state.stack[0].kind, StackItemKind::Spell { .. }));
        assert!(state
            .pending_events
            .iter()
            .any(|e| matches!(e, GameEvent::SpellCast { .. })));
    }

    #[test]
    fn test_cast_instant_with_target() {
        let instant = make_instant_card(20);
        let mut state = base_game(vec![(CardId(20), instant)]);

        // Instant can be cast at any priority step — set upkeep
        state.turn_phase = TurnPhase {
            phase: Phase::Beginning,
            step: Step::Upkeep,
        };
        state.priority = Some(PriorityState {
            holder: PlayerId(0),
            consecutive_passes: 0,
        });
        state.players[0].mana_pool.red = 1;

        let obj_id = put_card_in_hand(&mut state, CardId(20), PlayerId(0));
        let targets = vec![Target::Player(PlayerId(1))];
        let result = cast_spell(&mut state, PlayerId(0), obj_id, targets);

        assert!(result.is_ok(), "cast instant failed: {result:?}");
        assert_eq!(state.stack.len(), 1);
    }

    #[test]
    fn test_sorcery_speed_wrong_phase() {
        let creature = make_creature_card(10);
        let mut state = base_game(vec![(CardId(10), creature)]);

        // Combat phase — sorcery speed not allowed
        state.turn_phase = TurnPhase {
            phase: Phase::Combat,
            step: Step::DeclareAttackers,
        };
        state.priority = Some(PriorityState {
            holder: PlayerId(0),
            consecutive_passes: 0,
        });
        state.players[0].mana_pool.green = 1;
        state.players[0].mana_pool.colorless = 1;

        let obj_id = put_card_in_hand(&mut state, CardId(10), PlayerId(0));
        let result = cast_spell(&mut state, PlayerId(0), obj_id, vec![]);
        assert!(matches!(result, Err(GameError::SorcerySpeedOnly)));
    }

    #[test]
    fn test_insufficient_mana() {
        let creature = make_creature_card(10);
        let mut state = base_game(vec![(CardId(10), creature)]);
        set_main_phase_priority(&mut state);
        // No mana in pool

        let obj_id = put_card_in_hand(&mut state, CardId(10), PlayerId(0));
        let result = cast_spell(&mut state, PlayerId(0), obj_id, vec![]);
        assert!(matches!(result, Err(GameError::InsufficientMana)));
    }
}
