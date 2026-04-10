use mtg_types::ability::KeywordAbility;
use mtg_types::action::Target;
use mtg_types::effect::{DamageAmount, Effect, LifeAmount, PlayerRef, TargetRef};
use mtg_types::error::GameError;
use mtg_types::event::GameEvent;
use mtg_types::mana::ManaSymbol;
use mtg_types::object::GameObjectId;
use mtg_types::player::PlayerId;
use mtg_types::stack::StackItemKind;
use mtg_types::zone::Zone;

use crate::game::GameState;

/// Context passed through effect resolution carrying the source object and controller.
pub struct ResolutionContext {
    pub source: GameObjectId,
    pub controller: PlayerId,
    pub x_value: u32,
}

impl ResolutionContext {
    pub fn new(source: GameObjectId, controller: PlayerId) -> Self {
        Self {
            source,
            controller,
            x_value: 0,
        }
    }
}

/// Resolve a single `Effect` against the current `GameState`.
pub fn resolve_effect(
    state: &mut GameState,
    ctx: &ResolutionContext,
    targets: &[Target],
    effect: &Effect,
) -> Result<(), GameError> {
    match effect {
        Effect::Damage { amount, target } => {
            let resolved_targets = resolve_target_ref(state, ctx, targets, target)?;
            let dmg = resolve_damage_amount(state, ctx, amount);
            for t in resolved_targets {
                apply_damage(state, ctx.source, t, dmg)?;
            }
        }

        Effect::Destroy { target } => {
            let resolved_targets = resolve_target_ref(state, ctx, targets, target)?;
            for t in resolved_targets {
                if let Target::Object(obj_id) = t {
                    destroy_object(state, obj_id)?;
                }
            }
        }

        Effect::DrawCards { player, count } => {
            let player_ids = resolve_player_ref(state, ctx, player);
            for player_id in player_ids {
                for _ in 0..*count {
                    crate::zones::draw_card(state, player_id)?;
                    state
                        .pending_events
                        .push(GameEvent::CardDrawn { player: player_id });
                }
            }
        }

        Effect::GainLife { player, amount } => {
            let player_ids = resolve_player_ref(state, ctx, player);
            let amt = resolve_life_amount(ctx, amount);
            for player_id in player_ids {
                state.player_mut(player_id).life += amt as i32;
                state.pending_events.push(GameEvent::LifeGained {
                    player: player_id,
                    amount: amt,
                });
            }
        }

        Effect::LoseLife { player, amount } => {
            let player_ids = resolve_player_ref(state, ctx, player);
            let amt = resolve_life_amount(ctx, amount);
            for player_id in player_ids {
                state.player_mut(player_id).life -= amt as i32;
                state.pending_events.push(GameEvent::LifeLost {
                    player: player_id,
                    amount: amt,
                });
            }
        }

        Effect::Pump {
            target,
            power,
            toughness,
            duration,
        } => {
            let resolved_targets = resolve_target_ref(state, ctx, targets, target)?;
            let dur = match duration {
                mtg_types::effect::Duration::EndOfTurn => {
                    mtg_types::continuous::EffectDuration::EndOfTurn
                }
                mtg_types::effect::Duration::UntilEndOfNextTurn => {
                    mtg_types::continuous::EffectDuration::EndOfTurn
                }
                mtg_types::effect::Duration::Permanent => {
                    mtg_types::continuous::EffectDuration::Permanent
                }
            };
            for t in resolved_targets {
                if let Target::Object(obj_id) = t {
                    let ts = state.next_timestamp();
                    state.continuous_effects.push(
                        mtg_types::continuous::ContinuousEffect {
                            source: ctx.source,
                            effect_type: mtg_types::continuous::ContinuousEffectType::ModifyPT {
                                target: mtg_types::continuous::EffectTarget::Specific(obj_id),
                                power: *power,
                                toughness: *toughness,
                            },
                            timestamp: ts,
                            duration: dur,
                        },
                    );
                }
            }
        }

        Effect::Counter { target } => {
            let resolved_targets = resolve_target_ref(state, ctx, targets, target)?;
            for t in resolved_targets {
                if let Target::Object(obj_id) = t {
                    counter_spell(state, obj_id)?;
                }
            }
        }

        Effect::Exile { target } => {
            let resolved_targets = resolve_target_ref(state, ctx, targets, target)?;
            for t in resolved_targets {
                if let Target::Object(obj_id) = t {
                    crate::zones::move_object(state, obj_id, Zone::Exile)?;
                }
            }
        }

        Effect::ReturnToHand { target } => {
            let resolved_targets = resolve_target_ref(state, ctx, targets, target)?;
            for t in resolved_targets {
                if let Target::Object(obj_id) = t {
                    crate::zones::move_object(state, obj_id, Zone::Hand)?;
                }
            }
        }

        Effect::Discard { player, count } => {
            let player_ids = resolve_player_ref(state, ctx, player);
            for player_id in player_ids {
                for _ in 0..*count {
                    let hand_top = state.player(player_id).hand.first().copied();
                    if let Some(obj_id) = hand_top {
                        crate::zones::move_object(state, obj_id, Zone::Graveyard)?;
                    }
                }
            }
        }

        Effect::Tap { target } => {
            let resolved_targets = resolve_target_ref(state, ctx, targets, target)?;
            for t in resolved_targets {
                if let Target::Object(obj_id) = t {
                    if let Some(obj) = state.object_mut(obj_id) {
                        obj.tapped = true;
                    }
                    state
                        .pending_events
                        .push(GameEvent::ObjectTapped { object_id: obj_id });
                }
            }
        }

        Effect::Untap { target } => {
            let resolved_targets = resolve_target_ref(state, ctx, targets, target)?;
            for t in resolved_targets {
                if let Target::Object(obj_id) = t {
                    if let Some(obj) = state.object_mut(obj_id) {
                        obj.tapped = false;
                    }
                    state
                        .pending_events
                        .push(GameEvent::ObjectUntapped { object_id: obj_id });
                }
            }
        }

        Effect::AddMana { player, mana } => {
            let player_ids = resolve_player_ref(state, ctx, player);
            for player_id in player_ids {
                for sym in &mana.symbols {
                    match sym {
                        ManaSymbol::Colored(color) => {
                            state.player_mut(player_id).mana_pool.add(*color, 1);
                        }
                        ManaSymbol::Generic(n) | ManaSymbol::Colorless(n) => {
                            state.player_mut(player_id).mana_pool.add_colorless(*n);
                        }
                        ManaSymbol::X => {
                            state
                                .player_mut(player_id)
                                .mana_pool
                                .add_colorless(ctx.x_value);
                        }
                    }
                }
            }
        }

        Effect::PutCounters {
            target,
            counter_type,
            count,
        } => {
            let resolved_targets = resolve_target_ref(state, ctx, targets, target)?;
            for t in resolved_targets {
                if let Target::Object(obj_id) = t {
                    if let Some(obj) = state.object_mut(obj_id) {
                        obj.add_counters(*counter_type, *count);
                    }
                }
            }
        }

        Effect::RemoveCounters {
            target,
            counter_type,
            count,
        } => {
            let resolved_targets = resolve_target_ref(state, ctx, targets, target)?;
            for t in resolved_targets {
                if let Target::Object(obj_id) = t {
                    if let Some(obj) = state.object_mut(obj_id) {
                        obj.remove_counters(*counter_type, *count);
                    }
                }
            }
        }

        Effect::Sequence(effects) => {
            for sub_effect in effects {
                resolve_effect(state, ctx, targets, sub_effect)?;
            }
        }

        Effect::NoEffect => {}

        Effect::CreateToken { .. }
        | Effect::Search { .. }
        | Effect::Shuffle { .. }
        | Effect::Conditional { .. }
        | Effect::ForEach { .. }
        | Effect::Modal { .. } => {
            return Err(GameError::NotYetImplemented(format!(
                "effect variant not yet implemented: {:?}",
                effect
            )));
        }
    }

    Ok(())
}

/// Resolve a `TargetRef` to a list of concrete `Target`s.
pub fn resolve_target_ref(
    state: &GameState,
    ctx: &ResolutionContext,
    targets: &[Target],
    target_ref: &TargetRef,
) -> Result<Vec<Target>, GameError> {
    match target_ref {
        TargetRef::Chosen(index) => {
            let t = targets
                .get(*index)
                .copied()
                .ok_or_else(|| GameError::InvalidTarget(format!("no target at index {index}")))?;
            Ok(vec![t])
        }
        TargetRef::Source => Ok(vec![Target::Object(ctx.source)]),
        TargetRef::Controller => Ok(vec![Target::Player(ctx.controller)]),
        TargetRef::Each(filter) => {
            // Collect all objects on the battlefield matching the filter
            let matching: Vec<Target> = state
                .battlefield
                .iter()
                .filter_map(|&obj_id| {
                    let obj = state.object(obj_id)?;
                    let card = state.card(obj.card_id)?;
                    if let Some(ct) = filter.card_type {
                        if !card.card_types.contains(&ct) {
                            return None;
                        }
                    }
                    Some(Target::Object(obj_id))
                })
                .collect();
            Ok(matching)
        }
    }
}

/// Resolve a `PlayerRef` to a list of `PlayerId`s.
pub fn resolve_player_ref(
    state: &GameState,
    ctx: &ResolutionContext,
    player_ref: &PlayerRef,
) -> Vec<PlayerId> {
    match player_ref {
        PlayerRef::Controller => vec![ctx.controller],
        PlayerRef::TargetPlayer(index) => {
            // We don't have targets here easily, return controller as fallback
            // In a real implementation you'd thread targets through
            let _ = index;
            vec![ctx.controller]
        }
        PlayerRef::EachOpponent => state
            .alive_players()
            .into_iter()
            .filter(|&p| p != ctx.controller)
            .collect(),
        PlayerRef::EachPlayer => state.alive_players(),
    }
}

/// Resolve a `DamageAmount` to a concrete `u32`.
pub fn resolve_damage_amount(
    state: &GameState,
    ctx: &ResolutionContext,
    amount: &DamageAmount,
) -> u32 {
    match amount {
        DamageAmount::Fixed(n) => *n,
        DamageAmount::SourcePower => {
            crate::effects::calculate_effective_stats(state, ctx.source)
                .map(|s| s.power.max(0) as u32)
                .unwrap_or(0)
        }
        DamageAmount::X => ctx.x_value,
    }
}

/// Resolve a `LifeAmount` to a concrete `u32`.
pub fn resolve_life_amount(ctx: &ResolutionContext, amount: &LifeAmount) -> u32 {
    match amount {
        LifeAmount::Fixed(n) => *n,
        LifeAmount::X => ctx.x_value,
    }
}

/// Apply `amount` damage from `source` to `target`.
pub fn apply_damage(
    state: &mut GameState,
    source: GameObjectId,
    target: Target,
    amount: u32,
) -> Result<(), GameError> {
    if amount == 0 {
        return Ok(());
    }

    match target {
        Target::Player(player_id) => {
            state.player_mut(player_id).life -= amount as i32;
            state.pending_events.push(GameEvent::DamageDealt {
                source,
                target,
                amount,
                is_combat: false,
            });
        }
        Target::Object(obj_id) => {
            let obj = state
                .object_mut(obj_id)
                .ok_or(GameError::ObjectNotFound(obj_id))?;
            obj.damage_marked += amount;
            state.pending_events.push(GameEvent::DamageDealt {
                source,
                target,
                amount,
                is_combat: false,
            });
        }
    }

    Ok(())
}

/// Destroy an object: check indestructible, then move to graveyard.
pub fn destroy_object(state: &mut GameState, obj_id: GameObjectId) -> Result<(), GameError> {
    // Check indestructible
    let is_indestructible = if let Some(obj) = state.object(obj_id) {
        if let Some(card) = state.card(obj.card_id) {
            card.keywords.contains(&KeywordAbility::Indestructible)
        } else {
            false
        }
    } else {
        return Err(GameError::ObjectNotFound(obj_id));
    };

    if is_indestructible {
        return Ok(());
    }

    // Collect data for the event before moving
    let (card_id, owner) = {
        let obj = state
            .object(obj_id)
            .ok_or(GameError::ObjectNotFound(obj_id))?;
        (obj.card_id, obj.owner)
    };

    let new_id = crate::zones::move_object(state, obj_id, Zone::Graveyard)?;
    state.pending_events.push(GameEvent::ObjectDied {
        object_id: new_id,
        card_id,
        owner,
    });

    Ok(())
}

/// Counter a spell on the stack: remove the StackItem and move its card to the graveyard.
pub fn counter_spell(state: &mut GameState, obj_id: GameObjectId) -> Result<(), GameError> {
    // Find the stack item referencing this object
    let stack_item_index = state
        .stack
        .iter()
        .position(|item| match &item.kind {
            StackItemKind::Spell { object_id, .. } => *object_id == obj_id,
            _ => false,
        })
        .ok_or_else(|| {
            GameError::InvalidTarget("no spell on stack with that object id".to_string())
        })?;

    state.stack.remove(stack_item_index);

    // Move the object to the graveyard (if it still exists)
    if state.objects.contains_key(&obj_id) {
        crate::zones::move_object(state, obj_id, Zone::Graveyard)?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{new_game, GameConfig};
    use mtg_types::card::{Card, CardId, CardType, Supertype};
    use mtg_types::color::ColorSet;
    use mtg_types::effect::{DamageAmount, LifeAmount, TargetRef};
    use mtg_types::format::FormatRules;
    use mtg_types::mana::ManaCost;
    use mtg_types::object::GameObjectId;
    use mtg_types::player::PlayerId;
    use mtg_types::zone::Zone;
    use std::collections::HashMap;

    fn make_creature_card(id: u64) -> Card {
        Card {
            id: CardId(id),
            name: format!("Creature{id}"),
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

    fn test_game() -> GameState {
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
        let mut registry = HashMap::new();
        registry.insert(CardId(1), land);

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

    fn test_game_with_creature() -> (GameState, GameObjectId) {
        let creature = make_creature_card(99);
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
        let mut registry = HashMap::new();
        registry.insert(CardId(1), land);
        registry.insert(CardId(99), creature);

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
        let mut state = new_game(config, registry);

        // Manually place a creature object on the battlefield
        let obj_id = state.new_object_id();
        let mut obj =
            mtg_types::object::GameObject::new(obj_id, CardId(99), PlayerId(0), Zone::Battlefield);
        obj.damage_marked = 0;
        state.objects.insert(obj_id, obj);
        state.battlefield.push(obj_id);

        (state, obj_id)
    }

    #[test]
    fn test_damage_to_player() {
        let mut state = test_game();
        let ctx = ResolutionContext::new(GameObjectId(0), PlayerId(0));
        let targets = vec![Target::Player(PlayerId(1))];
        let effect = Effect::Damage {
            amount: DamageAmount::Fixed(3),
            target: TargetRef::Chosen(0),
        };

        let before_life = state.player(PlayerId(1)).life;
        resolve_effect(&mut state, &ctx, &targets, &effect).unwrap();
        assert_eq!(state.player(PlayerId(1)).life, before_life - 3);
        assert!(!state.pending_events.is_empty());
    }

    #[test]
    fn test_damage_to_creature() {
        let (mut state, creature_id) = test_game_with_creature();
        let ctx = ResolutionContext::new(GameObjectId(0), PlayerId(0));
        let targets = vec![Target::Object(creature_id)];
        let effect = Effect::Damage {
            amount: DamageAmount::Fixed(2),
            target: TargetRef::Chosen(0),
        };

        resolve_effect(&mut state, &ctx, &targets, &effect).unwrap();
        assert_eq!(state.object(creature_id).unwrap().damage_marked, 2);
    }

    #[test]
    fn test_draw_cards() {
        let mut state = test_game();
        let ctx = ResolutionContext::new(GameObjectId(0), PlayerId(0));
        let initial_hand = state.player(PlayerId(0)).hand.len();
        let initial_lib = state.player(PlayerId(0)).library.len();

        let effect = Effect::DrawCards {
            player: PlayerRef::Controller,
            count: 2,
        };
        resolve_effect(&mut state, &ctx, &[], &effect).unwrap();

        assert_eq!(state.player(PlayerId(0)).hand.len(), initial_hand + 2);
        assert_eq!(state.player(PlayerId(0)).library.len(), initial_lib - 2);
        let draw_events = state
            .pending_events
            .iter()
            .filter(|e| matches!(e, GameEvent::CardDrawn { .. }))
            .count();
        assert_eq!(draw_events, 2);
    }

    #[test]
    fn test_gain_life() {
        let mut state = test_game();
        let ctx = ResolutionContext::new(GameObjectId(0), PlayerId(0));
        let before_life = state.player(PlayerId(0)).life;

        let effect = Effect::GainLife {
            player: PlayerRef::Controller,
            amount: LifeAmount::Fixed(5),
        };
        resolve_effect(&mut state, &ctx, &[], &effect).unwrap();
        assert_eq!(state.player(PlayerId(0)).life, before_life + 5);
        assert!(state
            .pending_events
            .iter()
            .any(|e| matches!(e, GameEvent::LifeGained { amount: 5, .. })));
    }

    #[test]
    fn test_pump() {
        let (mut state, creature_id) = test_game_with_creature();
        let ctx = ResolutionContext::new(GameObjectId(0), PlayerId(0));
        let targets = vec![Target::Object(creature_id)];
        let effect = Effect::Pump {
            target: TargetRef::Chosen(0),
            power: 2,
            toughness: 2,
            duration: mtg_types::effect::Duration::EndOfTurn,
        };

        // Pump is a no-op until ContinuousEffect creation is implemented in Task 4
        resolve_effect(&mut state, &ctx, &targets, &effect).unwrap();
    }

    #[test]
    fn test_sequence() {
        let mut state = test_game();
        let ctx = ResolutionContext::new(GameObjectId(0), PlayerId(0));
        let before_life = state.player(PlayerId(1)).life;

        let effect = Effect::Sequence(vec![
            Effect::LoseLife {
                player: PlayerRef::EachOpponent,
                amount: LifeAmount::Fixed(2),
            },
            Effect::GainLife {
                player: PlayerRef::Controller,
                amount: LifeAmount::Fixed(2),
            },
        ]);
        resolve_effect(&mut state, &ctx, &[], &effect).unwrap();
        assert_eq!(state.player(PlayerId(1)).life, before_life - 2);
        assert_eq!(state.player(PlayerId(0)).life, 22);
    }
}
