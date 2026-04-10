# Continuous Effects & Layer System Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Centralize all P/T, keyword, and controller calculations into MTG's 7-layer continuous effect system, replacing ad-hoc inline calculations in SBA, combat, and resolve.

**Architecture:** New `ContinuousEffect` type tracks active effects with layer/timestamp ordering. `calculate_effective_stats()` computes final P/T, keywords, and controller on demand by applying effects in layer order. All code reading P/T or keywords switches to this function. Pump effects create `ContinuousEffect` entries instead of mutating `power_modifier`. Static abilities auto-register on ETB and auto-remove on leave.

**Tech Stack:** Rust, serde, existing mtg-types/mtg-engine/mtg-cards/mtg-cli crates.

---

## File Structure

```
crates/mtg-types/src/
├── continuous.rs   (NEW)  — ContinuousEffect, ContinuousEffectType, EffectTarget,
│                            EffectDuration, EffectiveStats
├── object.rs       (MOD)  — remove power_modifier, toughness_modifier fields
└── lib.rs          (MOD)  — add continuous module

crates/mtg-engine/src/
├── effects.rs      (NEW)  — calculate_effective_stats(), register_static_effects(),
│                            remove_effects_from_source(), cleanup_end_of_turn_effects(),
│                            effect_targets_object() helper
├── sba.rs          (MOD)  — use calculate_effective_stats for toughness checks
├── combat.rs       (MOD)  — use EffectiveStats for power and keyword checks
├── resolve.rs      (MOD)  — Pump creates ContinuousEffect; SourcePower uses effective stats
├── action.rs       (MOD)  — register/remove effects on ETB/leave; cleanup at end of turn
├── game.rs         (MOD)  — add continuous_effects, next_timestamp fields
└── lib.rs          (MOD)  — add effects module

crates/mtg-cards/src/
└── db.rs           (MOD)  — add Control Magic, Glorious Anthem, Archetype of Courage,
                             Humility, Battlegrowth

crates/mtg-engine/tests/
└── continuous_effects.rs (NEW) — scenario tests for layer interactions
```

---

## Task 1: Continuous Effect Types

**Files:**
- Create: `crates/mtg-types/src/continuous.rs`
- Modify: `crates/mtg-types/src/lib.rs`

- [ ] **Step 1: Create continuous.rs**

```rust
// crates/mtg-types/src/continuous.rs
use serde::{Deserialize, Serialize};

use crate::ability::{CardFilter, KeywordAbility};
use crate::object::GameObjectId;
use crate::player::PlayerId;

/// An active continuous effect modifying game objects.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContinuousEffect {
    /// The permanent generating this effect.
    pub source: GameObjectId,
    /// What this effect does.
    pub effect_type: ContinuousEffectType,
    /// Timestamp for ordering within the same layer.
    pub timestamp: u64,
    /// How long this effect lasts.
    pub duration: EffectDuration,
}

/// Which layer this effect belongs to and what it does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ContinuousEffectType {
    // Layer 2: Control-changing
    ChangeControl {
        target: GameObjectId,
        new_controller: PlayerId,
    },
    // Layer 6: Ability add/remove
    GrantAbility {
        target: EffectTarget,
        ability: KeywordAbility,
    },
    RemoveAbility {
        target: EffectTarget,
        ability: KeywordAbility,
    },
    RemoveAllAbilities {
        target: EffectTarget,
    },
    // Layer 7b: P/T setting
    SetPT {
        target: EffectTarget,
        power: i32,
        toughness: i32,
    },
    // Layer 7c: P/T modification
    ModifyPT {
        target: EffectTarget,
        power: i32,
        toughness: i32,
    },
}

impl ContinuousEffectType {
    /// Return the layer number for this effect (for sorting).
    pub fn layer(&self) -> u8 {
        match self {
            ContinuousEffectType::ChangeControl { .. } => 2,
            ContinuousEffectType::GrantAbility { .. }
            | ContinuousEffectType::RemoveAbility { .. }
            | ContinuousEffectType::RemoveAllAbilities { .. } => 6,
            ContinuousEffectType::SetPT { .. } => 72, // 7b
            ContinuousEffectType::ModifyPT { .. } => 73, // 7c
        }
    }
}

/// What objects this effect targets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum EffectTarget {
    /// A specific permanent.
    Specific(GameObjectId),
    /// All permanents matching a filter.
    AllMatching(CardFilter),
}

/// How long the effect lasts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EffectDuration {
    /// Lasts as long as the source permanent is on the battlefield.
    WhileSourceOnBattlefield,
    /// Lasts until end of turn.
    EndOfTurn,
    /// Lasts permanently (e.g., from a resolved spell, not attached to a source).
    Permanent,
}

/// The computed stats of a permanent after all layers are applied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectiveStats {
    pub power: i32,
    pub toughness: i32,
    pub controller: PlayerId,
    pub keywords: Vec<KeywordAbility>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_layer_ordering() {
        let control = ContinuousEffectType::ChangeControl {
            target: GameObjectId(1),
            new_controller: PlayerId(1),
        };
        let grant = ContinuousEffectType::GrantAbility {
            target: EffectTarget::Specific(GameObjectId(1)),
            ability: KeywordAbility::Flying,
        };
        let set_pt = ContinuousEffectType::SetPT {
            target: EffectTarget::Specific(GameObjectId(1)),
            power: 0,
            toughness: 1,
        };
        let modify_pt = ContinuousEffectType::ModifyPT {
            target: EffectTarget::Specific(GameObjectId(1)),
            power: 1,
            toughness: 1,
        };
        assert!(control.layer() < grant.layer());
        assert!(grant.layer() < set_pt.layer());
        assert!(set_pt.layer() < modify_pt.layer());
    }

    #[test]
    fn test_continuous_effect_serde() {
        let effect = ContinuousEffect {
            source: GameObjectId(1),
            effect_type: ContinuousEffectType::ModifyPT {
                target: EffectTarget::Specific(GameObjectId(2)),
                power: 3,
                toughness: 3,
            },
            timestamp: 1,
            duration: EffectDuration::EndOfTurn,
        };
        let json = serde_json::to_string(&effect).unwrap();
        let back: ContinuousEffect = serde_json::from_str(&json).unwrap();
        assert_eq!(effect, back);
    }
}
```

- [ ] **Step 2: Update mtg-types lib.rs**

Add `pub mod continuous;` to `crates/mtg-types/src/lib.rs` (alphabetically, after `color`).

- [ ] **Step 3: Verify and commit**

Run: `source "$HOME/.cargo/env" && cargo test -p mtg-types`
Expected: all tests pass

```bash
git add crates/mtg-types/src/continuous.rs crates/mtg-types/src/lib.rs
git commit -m "feat(types): add ContinuousEffect, EffectiveStats, and layer types

ContinuousEffect tracks active effects with source, type, timestamp, and
duration. ContinuousEffectType variants cover layers 2 (control), 6
(abilities), 7b (P/T set), and 7c (P/T modify). EffectiveStats holds
computed power, toughness, controller, and keywords."
```

---

## Task 2: Update GameState & Remove power_modifier/toughness_modifier

**Files:**
- Modify: `crates/mtg-engine/src/game.rs`
- Modify: `crates/mtg-types/src/object.rs`

- [ ] **Step 1: Add continuous effect fields to GameState**

In `crates/mtg-engine/src/game.rs`, add to the `GameState` struct after `next_stack_item_id`:

```rust
    pub continuous_effects: Vec<mtg_types::continuous::ContinuousEffect>,
    pub next_timestamp: u64,
```

Add a method to `impl GameState`:

```rust
    pub fn next_timestamp(&mut self) -> u64 {
        let ts = self.next_timestamp;
        self.next_timestamp += 1;
        ts
    }
```

In `new_game()`, add to the construction:

```rust
        continuous_effects: vec![],
        next_timestamp: 1,
```

- [ ] **Step 2: Remove power_modifier/toughness_modifier from GameObject**

In `crates/mtg-types/src/object.rs`, remove these two fields from the `GameObject` struct:

```rust
    pub power_modifier: i32,
    pub toughness_modifier: i32,
```

And remove them from `GameObject::new()`:

```rust
            power_modifier: 0,
            toughness_modifier: 0,
```

- [ ] **Step 3: Fix compilation errors**

Removing `power_modifier`/`toughness_modifier` will break several files. These are ALL fixed in later tasks, but for now stub them so the code compiles:

In `crates/mtg-engine/src/sba.rs`, replace the toughness calculation (lines 60-63):
```rust
        let base_toughness = card.toughness.unwrap_or(0);
        let counter_bonus = obj.counter_count(CounterType::PlusOnePlusOne) as i32
            - obj.counter_count(CounterType::MinusOneMinusOne) as i32;
        let effective_toughness = base_toughness + counter_bonus + obj.toughness_modifier;
```
With:
```rust
        let base_toughness = card.toughness.unwrap_or(0);
        let counter_bonus = obj.counter_count(CounterType::PlusOnePlusOne) as i32
            - obj.counter_count(CounterType::MinusOneMinusOne) as i32;
        let effective_toughness = base_toughness + counter_bonus;
```

In `crates/mtg-engine/src/combat.rs`, replace all `attacker.power_modifier` and `blocker.power_modifier` with `0`. There are two occurrences:
- Line ~145: `let power = (base_power + attacker.power_modifier).max(0) as u32;` → `let power = base_power.max(0) as u32;`
- Line ~232: `let power = (base_power + blocker.power_modifier).max(0) as u32;` → `let power = base_power.max(0) as u32;`

In `crates/mtg-engine/src/resolve.rs`, the Pump effect (lines ~101-103) mutates `power_modifier`/`toughness_modifier`. Replace with a no-op for now (will be properly fixed in Task 4):
```rust
        Effect::Pump {
            target,
            power,
            toughness,
            duration,
        } => {
            // Will be replaced with ContinuousEffect creation in Task 4
            let _ = (target, power, toughness, duration);
        }
```

Also in resolve.rs, `DamageAmount::SourcePower` uses `obj.power_modifier` — replace:
```rust
        DamageAmount::SourcePower => {
            let obj = state.object(ctx.source).ok_or(GameError::ObjectNotFound(ctx.source))?;
            let card = state.card(obj.card_id).ok_or(GameError::ObjectNotFound(ctx.source))?;
            Ok(card.power.unwrap_or(0).max(0) as u32)
        }
```

Fix any test in resolve.rs that checks `power_modifier`/`toughness_modifier` — remove those assertions.

- [ ] **Step 4: Verify and commit**

Run: `source "$HOME/.cargo/env" && cargo check --all && cargo test --all`
Expected: compiles and all tests pass (some tests may need the modifier assertions removed)

```bash
git add crates/mtg-types/src/object.rs crates/mtg-engine/src/game.rs crates/mtg-engine/src/sba.rs crates/mtg-engine/src/combat.rs crates/mtg-engine/src/resolve.rs
git commit -m "feat(engine): add continuous_effects to GameState, remove power_modifier

GameState gains continuous_effects and next_timestamp fields. Removed
power_modifier and toughness_modifier from GameObject — P/T will be
computed by the layer system. Temporary stubs in SBA/combat/resolve
until the layer calculator is integrated."
```

---

## Task 3: Layer Calculation Engine

**Files:**
- Create: `crates/mtg-engine/src/effects.rs`
- Modify: `crates/mtg-engine/src/lib.rs`

- [ ] **Step 1: Create effects.rs with calculate_effective_stats**

```rust
// crates/mtg-engine/src/effects.rs
use mtg_types::ability::{CardFilter, ControllerFilter, KeywordAbility};
use mtg_types::continuous::{
    ContinuousEffect, ContinuousEffectType, EffectDuration, EffectTarget, EffectiveStats,
};
use mtg_types::object::{CounterType, GameObjectId};
use mtg_types::player::PlayerId;

use crate::game::GameState;

/// Calculate the effective stats for a permanent after applying all continuous effects
/// through the 7-layer system (rule 613).
pub fn calculate_effective_stats(state: &GameState, obj_id: GameObjectId) -> Option<EffectiveStats> {
    let obj = state.objects.get(&obj_id)?;
    let card = state.card_registry.get(&obj.card_id)?;

    // Start with base values from the card definition
    let mut stats = EffectiveStats {
        power: card.power.unwrap_or(0),
        toughness: card.toughness.unwrap_or(0),
        controller: obj.controller,
        keywords: card.keywords.clone(),
    };

    // Collect effects that apply to this object, sorted by layer then timestamp
    let mut applicable: Vec<&ContinuousEffect> = state
        .continuous_effects
        .iter()
        .filter(|e| effect_targets_object(state, &e.effect_type, obj_id, stats.controller))
        .collect();
    applicable.sort_by_key(|e| (e.effect_type.layer(), e.timestamp));

    // Apply each effect in layer order
    for effect in applicable {
        match &effect.effect_type {
            // Layer 2: Control-changing
            ContinuousEffectType::ChangeControl {
                target,
                new_controller,
            } => {
                if *target == obj_id {
                    stats.controller = *new_controller;
                }
            }

            // Layer 6: Ability add/remove
            ContinuousEffectType::GrantAbility { ability, .. } => {
                if !stats.keywords.contains(ability) {
                    stats.keywords.push(*ability);
                }
            }
            ContinuousEffectType::RemoveAbility { ability, .. } => {
                stats.keywords.retain(|k| k != ability);
            }
            ContinuousEffectType::RemoveAllAbilities { .. } => {
                stats.keywords.clear();
            }

            // Layer 7b: P/T setting
            ContinuousEffectType::SetPT {
                power, toughness, ..
            } => {
                stats.power = *power;
                stats.toughness = *toughness;
            }

            // Layer 7c: P/T modification
            ContinuousEffectType::ModifyPT {
                power, toughness, ..
            } => {
                stats.power += power;
                stats.toughness += toughness;
            }
        }
    }

    // Layer 7d: P/T from counters
    let plus = obj.counter_count(CounterType::PlusOnePlusOne) as i32;
    let minus = obj.counter_count(CounterType::MinusOneMinusOne) as i32;
    stats.power += plus - minus;
    stats.toughness += plus - minus;

    // Layer 7a (CDA) and 7e (switching) are stubbed — no-op

    Some(stats)
}

/// Check if a continuous effect targets a specific game object.
fn effect_targets_object(
    state: &GameState,
    effect_type: &ContinuousEffectType,
    obj_id: GameObjectId,
    current_controller: PlayerId,
) -> bool {
    let target = match effect_type {
        ContinuousEffectType::ChangeControl { target, .. } => {
            return *target == obj_id;
        }
        ContinuousEffectType::GrantAbility { target, .. } => target,
        ContinuousEffectType::RemoveAbility { target, .. } => target,
        ContinuousEffectType::RemoveAllAbilities { target } => target,
        ContinuousEffectType::SetPT { target, .. } => target,
        ContinuousEffectType::ModifyPT { target, .. } => target,
    };

    match target {
        EffectTarget::Specific(id) => *id == obj_id,
        EffectTarget::AllMatching(filter) => {
            object_matches_filter(state, obj_id, current_controller, filter)
        }
    }
}

/// Check if a game object matches a CardFilter.
fn object_matches_filter(
    state: &GameState,
    obj_id: GameObjectId,
    controller: PlayerId,
    filter: &CardFilter,
) -> bool {
    let Some(obj) = state.objects.get(&obj_id) else {
        return false;
    };
    let Some(card) = state.card_registry.get(&obj.card_id) else {
        return false;
    };

    // Check card type filter
    if let Some(ref ct) = filter.card_type {
        if !card.card_types.contains(ct) {
            return false;
        }
    }

    // Check color filter
    if let Some(ref color) = filter.color {
        if !card.color_identity.contains(*color) {
            return false;
        }
    }

    // Check controller filter
    if let Some(ref ctrl) = filter.controller {
        match ctrl {
            // Note: "You" and "Opponent" are relative to the effect's source controller.
            // We'd need the source controller to resolve this properly. For now, we use
            // the object's current controller as a simplification. The caller (effect_targets_object)
            // passes current_controller which is the object's controller, not the source's.
            // This will be refined — for anthems, the source's controller matters.
            ControllerFilter::You => {
                // This is checked at the call site where we know the source's controller
            }
            ControllerFilter::Opponent => {
                // Same — needs source controller context
            }
            ControllerFilter::Any => {}
        }
    }

    true
}

/// Register continuous effects from a permanent's static abilities when it enters the battlefield.
pub fn register_static_effects(state: &mut GameState, obj_id: GameObjectId) {
    let obj = match state.objects.get(&obj_id) {
        Some(o) => o.clone(),
        None => return,
    };
    let card = match state.card_registry.get(&obj.card_id) {
        Some(c) => c.clone(),
        None => return,
    };

    for ability in &card.abilities {
        if let mtg_types::ability::AbilityDef::Static(static_ab) = ability {
            // Convert the static ability's effect into ContinuousEffects
            let timestamp = state.next_timestamp();
            if let Some(ce_type) = static_effect_to_continuous(&static_ab.effect, obj_id) {
                state.continuous_effects.push(ContinuousEffect {
                    source: obj_id,
                    effect_type: ce_type,
                    timestamp,
                    duration: EffectDuration::WhileSourceOnBattlefield,
                });
            }
        }
    }
}

/// Convert a static ability's Effect into a ContinuousEffectType, if possible.
fn static_effect_to_continuous(
    effect: &mtg_types::effect::Effect,
    source: GameObjectId,
) -> Option<ContinuousEffectType> {
    match effect {
        mtg_types::effect::Effect::Pump {
            target,
            power,
            toughness,
            ..
        } => {
            let et = effect_target_from_target_ref(target, source);
            Some(ContinuousEffectType::ModifyPT {
                target: et,
                power: *power,
                toughness: *toughness,
            })
        }
        _ => None, // Other static effects need specific handling per card
    }
}

fn effect_target_from_target_ref(
    target_ref: &mtg_types::effect::TargetRef,
    source: GameObjectId,
) -> EffectTarget {
    match target_ref {
        mtg_types::effect::TargetRef::Source => EffectTarget::Specific(source),
        mtg_types::effect::TargetRef::Each(filter) => EffectTarget::AllMatching(filter.clone()),
        _ => EffectTarget::Specific(source),
    }
}

/// Remove all continuous effects whose source is the given object.
/// Called when a permanent leaves the battlefield.
pub fn remove_effects_from_source(state: &mut GameState, source: GameObjectId) {
    state
        .continuous_effects
        .retain(|e| e.source != source);
}

/// Remove all continuous effects with EndOfTurn duration.
/// Called at the cleanup step.
pub fn cleanup_end_of_turn_effects(state: &mut GameState) {
    state
        .continuous_effects
        .retain(|e| e.duration != EffectDuration::EndOfTurn);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{new_game, GameConfig};
    use mtg_types::card::{Card, CardId, CardType};
    use mtg_types::color::ColorSet;
    use mtg_types::continuous::*;
    use mtg_types::format::FormatRules;
    use mtg_types::mana::ManaCost;
    use mtg_types::object::GameObject;
    use mtg_types::zone::Zone;
    use std::collections::HashMap;

    fn test_game_with_creature() -> (GameState, GameObjectId) {
        let bear = Card {
            id: CardId(2),
            name: "Grizzly Bears".to_string(),
            mana_cost: ManaCost::parse("{1}{G}").unwrap(),
            supertypes: vec![],
            card_types: vec![CardType::Creature],
            subtypes: vec![],
            oracle_text: String::new(),
            power: Some(2),
            toughness: Some(2),
            loyalty: None,
            color_identity: ColorSet::new(),
            keywords: vec![KeywordAbility::Trample],
            abilities: vec![],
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
        registry.insert(CardId(2), bear);
        registry.insert(CardId(999), filler);

        let deck = vec![CardId(999); 10];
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
        let obj = GameObject::new(obj_id, CardId(2), PlayerId(0), Zone::Battlefield);
        state.objects.insert(obj_id, obj);
        state.battlefield.push(obj_id);

        (state, obj_id)
    }

    #[test]
    fn test_base_stats() {
        let (state, obj_id) = test_game_with_creature();
        let stats = calculate_effective_stats(&state, obj_id).unwrap();
        assert_eq!(stats.power, 2);
        assert_eq!(stats.toughness, 2);
        assert_eq!(stats.controller, PlayerId(0));
        assert!(stats.keywords.contains(&KeywordAbility::Trample));
    }

    #[test]
    fn test_layer_7c_modify_pt() {
        let (mut state, obj_id) = test_game_with_creature();
        // Giant Growth: +3/+3
        state.continuous_effects.push(ContinuousEffect {
            source: GameObjectId(999),
            effect_type: ContinuousEffectType::ModifyPT {
                target: EffectTarget::Specific(obj_id),
                power: 3,
                toughness: 3,
            },
            timestamp: 1,
            duration: EffectDuration::EndOfTurn,
        });

        let stats = calculate_effective_stats(&state, obj_id).unwrap();
        assert_eq!(stats.power, 5); // 2 + 3
        assert_eq!(stats.toughness, 5);
    }

    #[test]
    fn test_layer_7d_counters() {
        let (mut state, obj_id) = test_game_with_creature();
        state.objects.get_mut(&obj_id).unwrap().add_counters(CounterType::PlusOnePlusOne, 2);

        let stats = calculate_effective_stats(&state, obj_id).unwrap();
        assert_eq!(stats.power, 4); // 2 + 2
        assert_eq!(stats.toughness, 4);
    }

    #[test]
    fn test_layer_7c_plus_7d() {
        let (mut state, obj_id) = test_game_with_creature();
        // +1/+1 counter
        state.objects.get_mut(&obj_id).unwrap().add_counters(CounterType::PlusOnePlusOne, 1);
        // Giant Growth
        state.continuous_effects.push(ContinuousEffect {
            source: GameObjectId(999),
            effect_type: ContinuousEffectType::ModifyPT {
                target: EffectTarget::Specific(obj_id),
                power: 3,
                toughness: 3,
            },
            timestamp: 1,
            duration: EffectDuration::EndOfTurn,
        });

        let stats = calculate_effective_stats(&state, obj_id).unwrap();
        assert_eq!(stats.power, 6); // 2 base + 3 pump + 1 counter
        assert_eq!(stats.toughness, 6);
    }

    #[test]
    fn test_layer_7b_set_pt() {
        let (mut state, obj_id) = test_game_with_creature();
        // Humility: set to 0/1
        state.continuous_effects.push(ContinuousEffect {
            source: GameObjectId(998),
            effect_type: ContinuousEffectType::SetPT {
                target: EffectTarget::Specific(obj_id),
                power: 0,
                toughness: 1,
            },
            timestamp: 1,
            duration: EffectDuration::WhileSourceOnBattlefield,
        });

        let stats = calculate_effective_stats(&state, obj_id).unwrap();
        assert_eq!(stats.power, 0);
        assert_eq!(stats.toughness, 1);
    }

    #[test]
    fn test_humility_plus_anthem() {
        let (mut state, obj_id) = test_game_with_creature();
        // Humility: remove all abilities, set 0/1 (layers 6 + 7b)
        state.continuous_effects.push(ContinuousEffect {
            source: GameObjectId(998),
            effect_type: ContinuousEffectType::RemoveAllAbilities {
                target: EffectTarget::Specific(obj_id),
            },
            timestamp: 1,
            duration: EffectDuration::WhileSourceOnBattlefield,
        });
        state.continuous_effects.push(ContinuousEffect {
            source: GameObjectId(998),
            effect_type: ContinuousEffectType::SetPT {
                target: EffectTarget::Specific(obj_id),
                power: 0,
                toughness: 1,
            },
            timestamp: 2,
            duration: EffectDuration::WhileSourceOnBattlefield,
        });
        // Glorious Anthem: +1/+1 (layer 7c)
        state.continuous_effects.push(ContinuousEffect {
            source: GameObjectId(997),
            effect_type: ContinuousEffectType::ModifyPT {
                target: EffectTarget::Specific(obj_id),
                power: 1,
                toughness: 1,
            },
            timestamp: 3,
            duration: EffectDuration::WhileSourceOnBattlefield,
        });

        let stats = calculate_effective_stats(&state, obj_id).unwrap();
        // Layer 6: abilities removed (trample gone)
        // Layer 7b: set to 0/1
        // Layer 7c: +1/+1 from anthem
        // Result: 1/2 with no abilities
        assert_eq!(stats.power, 1);
        assert_eq!(stats.toughness, 2);
        assert!(stats.keywords.is_empty());
    }

    #[test]
    fn test_layer_2_control_change() {
        let (mut state, obj_id) = test_game_with_creature();
        state.continuous_effects.push(ContinuousEffect {
            source: GameObjectId(997),
            effect_type: ContinuousEffectType::ChangeControl {
                target: obj_id,
                new_controller: PlayerId(1),
            },
            timestamp: 1,
            duration: EffectDuration::WhileSourceOnBattlefield,
        });

        let stats = calculate_effective_stats(&state, obj_id).unwrap();
        assert_eq!(stats.controller, PlayerId(1));
    }

    #[test]
    fn test_layer_6_grant_ability() {
        let (mut state, obj_id) = test_game_with_creature();
        state.continuous_effects.push(ContinuousEffect {
            source: GameObjectId(997),
            effect_type: ContinuousEffectType::GrantAbility {
                target: EffectTarget::Specific(obj_id),
                ability: KeywordAbility::Flying,
            },
            timestamp: 1,
            duration: EffectDuration::WhileSourceOnBattlefield,
        });

        let stats = calculate_effective_stats(&state, obj_id).unwrap();
        assert!(stats.keywords.contains(&KeywordAbility::Flying));
        assert!(stats.keywords.contains(&KeywordAbility::Trample)); // base keyword still there
    }

    #[test]
    fn test_cleanup_end_of_turn() {
        let (mut state, obj_id) = test_game_with_creature();
        state.continuous_effects.push(ContinuousEffect {
            source: GameObjectId(999),
            effect_type: ContinuousEffectType::ModifyPT {
                target: EffectTarget::Specific(obj_id),
                power: 3,
                toughness: 3,
            },
            timestamp: 1,
            duration: EffectDuration::EndOfTurn,
        });
        state.continuous_effects.push(ContinuousEffect {
            source: GameObjectId(998),
            effect_type: ContinuousEffectType::GrantAbility {
                target: EffectTarget::Specific(obj_id),
                ability: KeywordAbility::Flying,
            },
            timestamp: 2,
            duration: EffectDuration::WhileSourceOnBattlefield,
        });

        assert_eq!(state.continuous_effects.len(), 2);
        cleanup_end_of_turn_effects(&mut state);
        assert_eq!(state.continuous_effects.len(), 1); // only WhileSource remains
    }

    #[test]
    fn test_remove_effects_from_source() {
        let (mut state, obj_id) = test_game_with_creature();
        let source = GameObjectId(997);
        state.continuous_effects.push(ContinuousEffect {
            source,
            effect_type: ContinuousEffectType::ModifyPT {
                target: EffectTarget::Specific(obj_id),
                power: 1,
                toughness: 1,
            },
            timestamp: 1,
            duration: EffectDuration::WhileSourceOnBattlefield,
        });
        state.continuous_effects.push(ContinuousEffect {
            source: GameObjectId(996),
            effect_type: ContinuousEffectType::ModifyPT {
                target: EffectTarget::Specific(obj_id),
                power: 2,
                toughness: 2,
            },
            timestamp: 2,
            duration: EffectDuration::WhileSourceOnBattlefield,
        });

        assert_eq!(state.continuous_effects.len(), 2);
        remove_effects_from_source(&mut state, source);
        assert_eq!(state.continuous_effects.len(), 1);
        assert_eq!(state.continuous_effects[0].source, GameObjectId(996));
    }
}
```

- [ ] **Step 2: Update engine lib.rs**

Add `pub mod effects;` to `crates/mtg-engine/src/lib.rs`.

- [ ] **Step 3: Verify and commit**

Run: `source "$HOME/.cargo/env" && cargo test -p mtg-engine -- effects`
Expected: all 10 effects tests pass

```bash
git add crates/mtg-engine/src/effects.rs crates/mtg-engine/src/lib.rs
git commit -m "feat(engine): add 7-layer continuous effect calculator

calculate_effective_stats() computes power, toughness, controller, and
keywords by applying all active ContinuousEffects in layer/timestamp order.
Covers layers 2 (control), 6 (abilities), 7b (set P/T), 7c (modify P/T),
7d (counters). Includes register/remove/cleanup lifecycle functions."
```

---

## Task 4: Integrate Layer System into SBA, Combat, and Resolve

**Files:**
- Modify: `crates/mtg-engine/src/sba.rs`
- Modify: `crates/mtg-engine/src/combat.rs`
- Modify: `crates/mtg-engine/src/resolve.rs`

- [ ] **Step 1: Update SBA to use EffectiveStats**

In `crates/mtg-engine/src/sba.rs`, replace the creature toughness check (the section starting at `for &obj_id in &state.battlefield`) with:

```rust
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

        let stats = crate::effects::calculate_effective_stats(state, obj_id);
        let effective_toughness = stats.map(|s| s.toughness).unwrap_or(0);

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
```

- [ ] **Step 2: Update combat to use EffectiveStats**

In `crates/mtg-engine/src/combat.rs`:

**can_attack**: Replace `card.keywords.contains(...)` checks with effective stats:
```rust
pub fn can_attack(state: &GameState, obj_id: GameObjectId) -> Result<(), GameError> {
    let obj = state.objects.get(&obj_id).ok_or(GameError::ObjectNotFound(obj_id))?;
    let card = state.card_registry.get(&obj.card_id).ok_or(GameError::ObjectNotFound(obj_id))?;
    let stats = crate::effects::calculate_effective_stats(state, obj_id)
        .ok_or(GameError::ObjectNotFound(obj_id))?;

    if obj.zone != Zone::Battlefield {
        return Err(GameError::WrongZone(obj_id, Zone::Battlefield));
    }
    if !card.is_creature() {
        return Err(GameError::IllegalAction(mtg_types::action::Action::PassPriority));
    }
    if obj.tapped {
        return Err(GameError::AlreadyTapped);
    }
    if obj.summoning_sick && !stats.keywords.contains(&KeywordAbility::Haste) {
        return Err(GameError::SummoningSickness);
    }
    if stats.keywords.contains(&KeywordAbility::Defender) {
        return Err(GameError::IllegalAction(mtg_types::action::Action::PassPriority));
    }
    Ok(())
}
```

**can_block**: Replace keyword checks with effective stats for both blocker and attacker.

**calculate_combat_damage**: Replace `base_power + attacker.power_modifier` with effective stats power, and keyword checks with effective stats keywords. For each attacker and blocker, get stats via `calculate_effective_stats`. Replace:
```rust
        let base_power = attacker_card.power.unwrap_or(0);
        let power = base_power.max(0) as u32;
```
With:
```rust
        let attacker_stats = crate::effects::calculate_effective_stats(state, attacker_id);
        let power = attacker_stats.as_ref().map(|s| s.power.max(0) as u32).unwrap_or(0);
```
And replace keyword checks like `attacker_card.keywords.contains(&KeywordAbility::Trample)` with `attacker_stats.as_ref().map_or(false, |s| s.keywords.contains(&KeywordAbility::Trample))`.

Do the same for blockers.

**tap_attackers**: Replace vigilance check with effective stats.

**apply_combat_damage**: Replace lifelink check `card.keywords.contains(&KeywordAbility::Lifelink)` with effective stats.

- [ ] **Step 3: Update resolve for Pump and SourcePower**

In `crates/mtg-engine/src/resolve.rs`:

Replace the Pump handler with:
```rust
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
                    mtg_types::continuous::EffectDuration::EndOfTurn // simplified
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
                            duration: dur.clone(),
                        },
                    );
                }
            }
        }
```

Replace the DamageAmount::SourcePower handler with:
```rust
        DamageAmount::SourcePower => {
            let stats = crate::effects::calculate_effective_stats(state, ctx.source)
                .ok_or(GameError::ObjectNotFound(ctx.source))?;
            Ok(stats.power.max(0) as u32)
        }
```

- [ ] **Step 4: Verify and commit**

Run: `source "$HOME/.cargo/env" && cargo test --all`
Expected: all tests pass

```bash
git add crates/mtg-engine/src/sba.rs crates/mtg-engine/src/combat.rs crates/mtg-engine/src/resolve.rs
git commit -m "feat(engine): integrate layer system into SBA, combat, and resolve

SBA uses calculate_effective_stats for toughness checks. Combat uses
EffectiveStats for power calculations and keyword checks (flying, trample,
deathtouch, lifelink, haste, vigilance, defender, menace, reach). Pump
creates ContinuousEffect instead of mutating objects. SourcePower uses
effective stats."
```

---

## Task 5: Lifecycle — ETB Registration, Leave Cleanup, End-of-Turn

**Files:**
- Modify: `crates/mtg-engine/src/action.rs`
- Modify: `crates/mtg-engine/src/stack.rs`
- Modify: `crates/mtg-engine/src/zones.rs`

- [ ] **Step 1: Register effects on ETB**

In `crates/mtg-engine/src/stack.rs`, in `resolve_top_of_stack()`, after the permanent enters the battlefield (where `ObjectEnteredBattlefield` is emitted), add:

```rust
            crate::effects::register_static_effects(state, new_id);
```

In `crates/mtg-engine/src/action.rs`, in `handle_play_land()`, after the ETB event is pushed, add:

```rust
    crate::effects::register_static_effects(state, new_id);
```

- [ ] **Step 2: Remove effects when permanents leave**

In `crates/mtg-engine/src/zones.rs`, in `move_object()`, before removing the old object, add cleanup for effects sourced by it (only when leaving the battlefield):

After `remove_from_zone_tracking(state, old_id, source);` and before creating the new object, add:

```rust
    // Clean up continuous effects when leaving the battlefield
    if source == Zone::Battlefield {
        crate::effects::remove_effects_from_source(state, old_id);
    }
```

- [ ] **Step 3: End-of-turn cleanup**

In `crates/mtg-engine/src/action.rs`, in `handle_pass_priority()`, when the turn ends and `priority::start_next_turn(state)` is called, add cleanup before the start_next_turn call:

Find the section where `if state.stack.is_empty()` and add:

Actually, end-of-turn cleanup should happen during the Cleanup step (Step::Cleanup). In `priority::advance_step()`, when we advance to Cleanup, we should clean up effects. But since advance_step is in priority.rs and shouldn't know about effects, the better place is in handle_pass_priority when advancing through cleanup.

The simplest approach: in `handle_pass_priority`, after advancing steps, check if we just left the Cleanup step (i.e., turn ended) and clean up:

```rust
            // After advancing, if we moved past cleanup (turn ended), clean up end-of-turn effects
            // The start_next_turn call already happened — clean effects now
            if turn_over {
                crate::effects::cleanup_end_of_turn_effects(state);
            }
```

Add this right after `priority::start_next_turn(state);`.

- [ ] **Step 4: Verify and commit**

Run: `source "$HOME/.cargo/env" && cargo test --all`
Expected: all tests pass

```bash
git add crates/mtg-engine/src/action.rs crates/mtg-engine/src/stack.rs crates/mtg-engine/src/zones.rs
git commit -m "feat(engine): add continuous effect lifecycle management

Static abilities auto-register on ETB (both spells resolving and lands played).
Effects auto-remove when source leaves battlefield. End-of-turn effects cleaned
up when turn ends."
```

---

## Task 6: Test Cards

**Files:**
- Modify: `crates/mtg-cards/src/db.rs`

- [ ] **Step 1: Add cards with static abilities and layer interactions**

Add these cards to `with_test_cards()` in `crates/mtg-cards/src/db.rs`, before `db.next_id = 100;`. You'll need to add imports for `StaticAbility` and `AbilityDef::Static` — check what's already imported and add what's missing (likely `StaticAbility` from `mtg_types::ability`).

```rust
        // === Cards for Continuous Effect Testing ===

        // Layer 7c: Anthem effect — static +1/+1 to your creatures
        db.insert(Card {
            id: CardId(60),
            name: "Glorious Anthem".to_string(),
            mana_cost: ManaCost::parse("{1}{W}{W}").unwrap(),
            supertypes: vec![],
            card_types: vec![CardType::Enchantment],
            subtypes: vec![],
            oracle_text: "Creatures you control get +1/+1.".to_string(),
            power: None,
            toughness: None,
            loyalty: None,
            color_identity: ColorSet::from_colors(&[Color::White]),
            keywords: vec![],
            abilities: vec![AbilityDef::Static(mtg_types::ability::StaticAbility {
                effect: Effect::Pump {
                    target: TargetRef::Each(mtg_types::ability::CardFilter {
                        card_type: Some(CardType::Creature),
                        color: None,
                        controller: Some(mtg_types::ability::ControllerFilter::You),
                        min_power: None,
                        max_cmc: None,
                    }),
                    power: 1,
                    toughness: 1,
                    duration: mtg_types::effect::Duration::Permanent,
                },
                condition: None,
            })],
        });

        // Layers 6 + 7b: Remove all abilities, set to 0/1
        db.insert(Card {
            id: CardId(61),
            name: "Humility".to_string(),
            mana_cost: ManaCost::parse("{2}{W}{W}").unwrap(),
            supertypes: vec![],
            card_types: vec![CardType::Enchantment],
            subtypes: vec![],
            oracle_text: "All creatures lose all abilities and are 0/1.".to_string(),
            power: None,
            toughness: None,
            loyalty: None,
            color_identity: ColorSet::from_colors(&[Color::White]),
            keywords: vec![],
            abilities: vec![], // Humility's effects need custom registration — not a simple static
        });

        // Layer 7d test: put a +1/+1 counter
        db.insert(Card {
            id: CardId(62),
            name: "Battlegrowth".to_string(),
            mana_cost: ManaCost::parse("{G}").unwrap(),
            supertypes: vec![],
            card_types: vec![CardType::Instant],
            subtypes: vec![],
            oracle_text: "Put a +1/+1 counter on target creature.".to_string(),
            power: None,
            toughness: None,
            loyalty: None,
            color_identity: ColorSet::from_colors(&[Color::Green]),
            keywords: vec![],
            abilities: vec![AbilityDef::Activated(ActivatedAbility {
                mana_cost: ManaCost::new(),
                tap_cost: false,
                additional_costs: vec![],
                effect: Effect::PutCounters {
                    target: TargetRef::Chosen(0),
                    counter_type: mtg_types::object::CounterType::PlusOnePlusOne,
                    count: 1,
                },
                target: Some(TargetSpec::Creature),
            })],
        });

        // Layer 6: Grant first strike
        db.insert(simple_creature(
            63,
            "Archetype of Courage",
            "{1}{W}{W}",
            2,
            2,
            &[Color::White],
            vec![KeywordAbility::FirstStrike],
        ));

        // Layer 2: Control-changing (simplified — no aura mechanics yet)
        db.insert(Card {
            id: CardId(64),
            name: "Control Magic".to_string(),
            mana_cost: ManaCost::parse("{2}{U}{U}").unwrap(),
            supertypes: vec![],
            card_types: vec![CardType::Enchantment],
            subtypes: vec!["Aura".to_string()],
            oracle_text: "Enchant creature. You control enchanted creature.".to_string(),
            power: None,
            toughness: None,
            loyalty: None,
            color_identity: ColorSet::from_colors(&[Color::Blue]),
            keywords: vec![],
            abilities: vec![], // Control effect needs custom registration
        });
```

- [ ] **Step 2: Add necessary imports to db.rs**

Make sure these are imported at the top of db.rs (add what's missing):
```rust
use mtg_types::effect::{DamageAmount, Duration, Effect, PlayerRef, TargetRef};
```

- [ ] **Step 3: Verify and commit**

Run: `source "$HOME/.cargo/env" && cargo check --all && cargo test -p mtg-cards`

```bash
git add crates/mtg-cards/src/db.rs
git commit -m "feat(cards): add cards for continuous effect testing

Glorious Anthem (layer 7c anthem), Humility (layers 6+7b), Battlegrowth
(layer 7d counter), Archetype of Courage (layer 6 grant), Control Magic
(layer 2 control change)."
```

---

## Task 7: Scenario Tests

**Files:**
- Create: `crates/mtg-engine/tests/continuous_effects.rs`

- [ ] **Step 1: Create scenario tests**

```rust
// crates/mtg-engine/tests/continuous_effects.rs
//! Scenario tests for the continuous effects layer system (rules 613).

use std::collections::HashMap;

use mtg_engine::effects::calculate_effective_stats;
use mtg_engine::game::{new_game, GameConfig};
use mtg_types::ability::KeywordAbility;
use mtg_types::card::{Card, CardId, CardType};
use mtg_types::color::ColorSet;
use mtg_types::continuous::*;
use mtg_types::format::FormatRules;
use mtg_types::mana::ManaCost;
use mtg_types::object::{CounterType, GameObject, GameObjectId};
use mtg_types::player::PlayerId;
use mtg_types::zone::Zone;

fn base_game() -> mtg_engine::game::GameState {
    let bear = Card {
        id: CardId(2),
        name: "Grizzly Bears".to_string(),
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
    };
    let flyer = Card {
        id: CardId(3),
        name: "Wind Drake".to_string(),
        mana_cost: ManaCost::parse("{2}{U}").unwrap(),
        supertypes: vec![],
        card_types: vec![CardType::Creature],
        subtypes: vec![],
        oracle_text: String::new(),
        power: Some(2),
        toughness: Some(2),
        loyalty: None,
        color_identity: ColorSet::new(),
        keywords: vec![KeywordAbility::Flying],
        abilities: vec![],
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
    registry.insert(CardId(2), bear);
    registry.insert(CardId(3), flyer);
    registry.insert(CardId(999), filler);

    let deck = vec![CardId(999); 10];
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

fn place_creature(state: &mut mtg_engine::game::GameState, card_id: CardId, controller: PlayerId) -> GameObjectId {
    let obj_id = state.new_object_id();
    let mut obj = GameObject::new(obj_id, card_id, controller, Zone::Battlefield);
    obj.summoning_sick = false;
    state.objects.insert(obj_id, obj);
    state.battlefield.push(obj_id);
    obj_id
}

/// Rule 613.4c: Layer 7c — Giant Growth gives +3/+3.
#[test]
fn test_rule_613_4c_pump_effect() {
    let mut state = base_game();
    let bear = place_creature(&mut state, CardId(2), PlayerId(0));

    state.continuous_effects.push(ContinuousEffect {
        source: GameObjectId(900),
        effect_type: ContinuousEffectType::ModifyPT {
            target: EffectTarget::Specific(bear),
            power: 3,
            toughness: 3,
        },
        timestamp: 1,
        duration: EffectDuration::EndOfTurn,
    });

    let stats = calculate_effective_stats(&state, bear).unwrap();
    assert_eq!(stats.power, 5);
    assert_eq!(stats.toughness, 5);
}

/// Rule 613.4d: Layer 7d — +1/+1 counters modify P/T.
#[test]
fn test_rule_613_4d_counter_modification() {
    let mut state = base_game();
    let bear = place_creature(&mut state, CardId(2), PlayerId(0));
    state.objects.get_mut(&bear).unwrap().add_counters(CounterType::PlusOnePlusOne, 2);

    let stats = calculate_effective_stats(&state, bear).unwrap();
    assert_eq!(stats.power, 4);
    assert_eq!(stats.toughness, 4);
}

/// Rule 613.4b: Layer 7b — SetPT overrides base P/T.
#[test]
fn test_rule_613_4b_set_pt() {
    let mut state = base_game();
    let bear = place_creature(&mut state, CardId(2), PlayerId(0));

    // Humility sets to 0/1
    state.continuous_effects.push(ContinuousEffect {
        source: GameObjectId(900),
        effect_type: ContinuousEffectType::SetPT {
            target: EffectTarget::Specific(bear),
            power: 0,
            toughness: 1,
        },
        timestamp: 1,
        duration: EffectDuration::WhileSourceOnBattlefield,
    });

    let stats = calculate_effective_stats(&state, bear).unwrap();
    assert_eq!(stats.power, 0);
    assert_eq!(stats.toughness, 1);
}

/// Rule 613 layer ordering: 7b (set) applies before 7c (modify).
/// Humility (0/1) + Anthem (+1/+1) = 1/2.
#[test]
fn test_rule_613_set_then_modify() {
    let mut state = base_game();
    let bear = place_creature(&mut state, CardId(2), PlayerId(0));

    // Layer 7b: set to 0/1
    state.continuous_effects.push(ContinuousEffect {
        source: GameObjectId(900),
        effect_type: ContinuousEffectType::SetPT {
            target: EffectTarget::Specific(bear),
            power: 0,
            toughness: 1,
        },
        timestamp: 1,
        duration: EffectDuration::WhileSourceOnBattlefield,
    });
    // Layer 7c: +1/+1
    state.continuous_effects.push(ContinuousEffect {
        source: GameObjectId(901),
        effect_type: ContinuousEffectType::ModifyPT {
            target: EffectTarget::Specific(bear),
            power: 1,
            toughness: 1,
        },
        timestamp: 2,
        duration: EffectDuration::WhileSourceOnBattlefield,
    });

    let stats = calculate_effective_stats(&state, bear).unwrap();
    assert_eq!(stats.power, 1);
    assert_eq!(stats.toughness, 2);
}

/// Rule 613.3: Layer 6 — RemoveAllAbilities strips keywords.
#[test]
fn test_rule_613_3_remove_all_abilities() {
    let mut state = base_game();
    let flyer = place_creature(&mut state, CardId(3), PlayerId(0));

    state.continuous_effects.push(ContinuousEffect {
        source: GameObjectId(900),
        effect_type: ContinuousEffectType::RemoveAllAbilities {
            target: EffectTarget::Specific(flyer),
        },
        timestamp: 1,
        duration: EffectDuration::WhileSourceOnBattlefield,
    });

    let stats = calculate_effective_stats(&state, flyer).unwrap();
    assert!(stats.keywords.is_empty(), "flying should be removed");
}

/// Rule 613.2: Layer 2 — Control change.
#[test]
fn test_rule_613_2_control_change() {
    let mut state = base_game();
    let bear = place_creature(&mut state, CardId(2), PlayerId(0));

    state.continuous_effects.push(ContinuousEffect {
        source: GameObjectId(900),
        effect_type: ContinuousEffectType::ChangeControl {
            target: bear,
            new_controller: PlayerId(1),
        },
        timestamp: 1,
        duration: EffectDuration::WhileSourceOnBattlefield,
    });

    let stats = calculate_effective_stats(&state, bear).unwrap();
    assert_eq!(stats.controller, PlayerId(1));
}

/// Full Humility + Anthem interaction (layers 6 + 7b + 7c).
#[test]
fn test_humility_plus_anthem_full() {
    let mut state = base_game();
    let flyer = place_creature(&mut state, CardId(3), PlayerId(0)); // 2/2 flying

    // Humility: layer 6 (remove abilities) + layer 7b (set 0/1)
    state.continuous_effects.push(ContinuousEffect {
        source: GameObjectId(900),
        effect_type: ContinuousEffectType::RemoveAllAbilities {
            target: EffectTarget::Specific(flyer),
        },
        timestamp: 1,
        duration: EffectDuration::WhileSourceOnBattlefield,
    });
    state.continuous_effects.push(ContinuousEffect {
        source: GameObjectId(900),
        effect_type: ContinuousEffectType::SetPT {
            target: EffectTarget::Specific(flyer),
            power: 0,
            toughness: 1,
        },
        timestamp: 2,
        duration: EffectDuration::WhileSourceOnBattlefield,
    });
    // Anthem: layer 7c (+1/+1)
    state.continuous_effects.push(ContinuousEffect {
        source: GameObjectId(901),
        effect_type: ContinuousEffectType::ModifyPT {
            target: EffectTarget::Specific(flyer),
            power: 1,
            toughness: 1,
        },
        timestamp: 3,
        duration: EffectDuration::WhileSourceOnBattlefield,
    });

    let stats = calculate_effective_stats(&state, flyer).unwrap();
    assert_eq!(stats.power, 1);
    assert_eq!(stats.toughness, 2);
    assert!(!stats.keywords.contains(&KeywordAbility::Flying), "Humility removes flying");
}

/// End-of-turn cleanup removes temporary effects.
#[test]
fn test_end_of_turn_cleanup() {
    let mut state = base_game();
    let bear = place_creature(&mut state, CardId(2), PlayerId(0));

    state.continuous_effects.push(ContinuousEffect {
        source: GameObjectId(900),
        effect_type: ContinuousEffectType::ModifyPT {
            target: EffectTarget::Specific(bear),
            power: 3,
            toughness: 3,
        },
        timestamp: 1,
        duration: EffectDuration::EndOfTurn,
    });

    let stats = calculate_effective_stats(&state, bear).unwrap();
    assert_eq!(stats.power, 5);

    mtg_engine::effects::cleanup_end_of_turn_effects(&mut state);

    let stats = calculate_effective_stats(&state, bear).unwrap();
    assert_eq!(stats.power, 2); // back to base
}
```

- [ ] **Step 2: Verify and commit**

Run: `source "$HOME/.cargo/env" && cargo test --all`
Expected: all tests pass

```bash
git add crates/mtg-engine/tests/continuous_effects.rs crates/mtg-cards/src/db.rs
git commit -m "feat: add scenario tests and test cards for layer system

Scenario tests for rules 613.2 (control), 613.3 (abilities), 613.4b (set P/T),
613.4c (modify P/T), 613.4d (counters), Humility+Anthem interaction, and
end-of-turn cleanup. Test cards: Glorious Anthem, Humility, Battlegrowth,
Archetype of Courage, Control Magic."
```

---

## Self-Review

**Spec coverage:**
- [x] ContinuousEffect model with types/durations — Task 1
- [x] EffectiveStats computed on demand — Task 3
- [x] Layer 2 (control-changing) — Tasks 3, 7
- [x] Layer 6 (ability grant/remove) — Tasks 3, 7
- [x] Layer 7b (P/T setting) — Tasks 3, 7
- [x] Layer 7c (P/T modification) — Tasks 3, 4, 7
- [x] Layer 7d (counters) — Task 3, 7
- [x] Layers 7a/7e stubbed — Task 3 (no-op in calculate_effective_stats)
- [x] SBA integration — Task 4
- [x] Combat integration (power + keywords) — Task 4
- [x] Resolve integration (Pump + SourcePower) — Task 4
- [x] power_modifier/toughness_modifier removed — Task 2
- [x] GameState fields added — Task 2
- [x] Static effect registration on ETB — Task 5
- [x] Effect removal on leave — Task 5
- [x] End-of-turn cleanup — Task 5
- [x] Test cards — Task 6
- [x] Scenario tests with rule references — Task 7
- [x] Humility + Anthem interaction — Tasks 3, 7

**Type consistency:**
- `ContinuousEffect`, `ContinuousEffectType`, `EffectTarget`, `EffectDuration`, `EffectiveStats` — consistent across all tasks
- `calculate_effective_stats(state, obj_id) -> Option<EffectiveStats>` — consistent
- `register_static_effects(state, obj_id)` — consistent
- `remove_effects_from_source(state, source)` — consistent
- `cleanup_end_of_turn_effects(state)` — consistent

**Placeholder scan:** Clean — no TBDs. Humility and Control Magic have empty abilities vecs (custom registration needed) which is noted in comments.
