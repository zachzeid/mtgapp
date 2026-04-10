# Continuous Effects & Layer System — Design Spec

**Date:** 2026-04-09
**Status:** Draft
**Scope:** 7-layer continuous effect system (layers 2, 6, 7a-7e implemented; 1, 3, 4, 5 stubbed), computed-on-demand EffectiveStats, integration into SBA/combat/resolve
**Depends on:** Phase 1 (types, engine), Phase 2 (stack, resolution, events, triggers)

## Overview

The engine currently calculates power/toughness ad-hoc in three places (SBA, combat, resolve) using raw `card.power + counter_bonus + power_modifier`. Keywords are read directly from card definitions. This phase centralizes all of that into MTG's 7-layer continuous effect system (rule 613), where a single `calculate_effective_stats()` function computes the final power, toughness, controller, and keywords for any permanent after applying all active effects in the correct layer and timestamp order.

## Continuous Effect Model

```rust
pub struct ContinuousEffect {
    pub source: GameObjectId,
    pub effect_type: ContinuousEffectType,
    pub timestamp: u64,
    pub duration: EffectDuration,
}

pub enum ContinuousEffectType {
    // Layer 2: Control-changing
    ChangeControl { target: GameObjectId, new_controller: PlayerId },
    // Layer 6: Ability add/remove
    GrantAbility { target: EffectTarget, ability: KeywordAbility },
    RemoveAbility { target: EffectTarget, ability: KeywordAbility },
    RemoveAllAbilities { target: EffectTarget },
    // Layer 7b: P/T setting
    SetPT { target: EffectTarget, power: i32, toughness: i32 },
    // Layer 7c: P/T modification
    ModifyPT { target: EffectTarget, power: i32, toughness: i32 },
}

pub enum EffectTarget {
    Specific(GameObjectId),
    AllMatching(CardFilter),
}

pub enum EffectDuration {
    WhileSourceOnBattlefield,
    EndOfTurn,
    Permanent,
}
```

`GameState` gets two new fields:
- `continuous_effects: Vec<ContinuousEffect>` — all active continuous effects
- `next_timestamp: u64` — monotonically increasing, assigned when effects are created

## EffectiveStats & Layer Calculation

```rust
pub struct EffectiveStats {
    pub power: i32,
    pub toughness: i32,
    pub controller: PlayerId,
    pub keywords: Vec<KeywordAbility>,
}
```

`calculate_effective_stats(state, obj_id) -> EffectiveStats`:

1. **Base values** from `Card` definition: power, toughness, controller = object's controller, keywords from card
2. **Layer 2** — control-changing effects, timestamp order. `ChangeControl` updates controller.
3. **Layer 6** — ability add/remove, timestamp order. `GrantAbility` adds keyword. `RemoveAllAbilities` clears all keywords.
4. **Layer 7a** — characteristic-defining abilities (stubbed, no-op)
5. **Layer 7b** — P/T setting, timestamp order. `SetPT` replaces power and toughness.
6. **Layer 7c** — P/T modifications, timestamp order. `ModifyPT` adds to power/toughness.
7. **Layer 7d** — counters. +1/+1 adds, -1/-1 subtracts. Read from `GameObject.counters`.
8. **Layer 7e** — P/T switching (stubbed, no-op)

Effects are filtered to those targeting the object (either `Specific(obj_id)` match or `AllMatching(filter)` where the object matches), sorted by timestamp within each layer, and applied sequentially. Layer number is absolute — layer 7b always before 7c regardless of timestamp.

## Integration Points

### SBA (`sba.rs`)
Replace:
```rust
let effective_toughness = base_toughness + counter_bonus + obj.toughness_modifier;
```
With:
```rust
let stats = calculate_effective_stats(state, obj_id);
let effective_toughness = stats.toughness;
```

### Combat (`combat.rs`)
Replace all `card.power + obj.power_modifier` and `card.keywords.contains(...)` reads with `EffectiveStats`. A creature granted flying by an enchantment is now correctly only blockable by flyers/reach.

### Resolve (`resolve.rs`)
- `DamageAmount::SourcePower` uses `calculate_effective_stats()` instead of raw card power
- `Effect::Pump` no longer mutates `obj.power_modifier`. Instead it pushes a `ContinuousEffect::ModifyPT` with `EndOfTurn` duration onto `state.continuous_effects`

### Permanent Lifecycle
- **ETB:** when a permanent enters the battlefield, scan its `AbilityDef::Static` entries and register corresponding `ContinuousEffect` entries with `WhileSourceOnBattlefield` duration
- **Leaves battlefield:** remove all `ContinuousEffect` entries where `source == obj_id`

### End-of-Turn Cleanup
At the cleanup step, remove all `ContinuousEffect` entries with `duration == EndOfTurn`.

### Removed Fields
`GameObject.power_modifier` and `GameObject.toughness_modifier` are removed. All P/T modification is handled through the layer system.

## Test Cards

### Layer 2 (Control-changing)
- **Control Magic** — Enchantment Aura, `{2}{U}{U}`: "You control enchanted creature." Static ability registers `ChangeControl` targeting the enchanted creature.

### Layer 6 (Ability add/remove)
- **Archetype of Courage** — Creature, `{1}{W}{W}`, 2/2: "Creatures you control have first strike. Creatures your opponents control lose first strike." Two static effects: `GrantAbility(AllMatching(your creatures), FirstStrike)` and a removal for opponents.

### Layers 6 + 7b (Combined)
- **Humility** — Enchantment, `{2}{W}{W}`: "All creatures lose all abilities and are 0/1." `RemoveAllAbilities(AllMatching(all creatures))` at layer 6, `SetPT(AllMatching(all creatures), 0, 1)` at layer 7b.

### Layer 7c (P/T modification — anthem)
- **Glorious Anthem** — Enchantment, `{1}{W}{W}`: "Creatures you control get +1/+1." Static ability registers `ModifyPT(AllMatching(your creatures), +1, +1)`.

### Layer 7d (Counters)
- **Battlegrowth** — Instant, `{G}`: "Put a +1/+1 counter on target creature." Uses existing `Effect::PutCounters`.

### Key Interaction Tests
- **Humility + Glorious Anthem:** Layer 6 removes abilities → Layer 7b sets to 0/1 → Layer 7c anthem gives +1/+1 → result: 1/2 with no abilities
- **Counters + Pump:** +1/+1 counter (layer 7d) + Giant Growth (layer 7c) on a 2/2 = 6/6
- **Control change + ability grant:** Control Magic takes creature, Glorious Anthem only buffs your creatures — stolen creature now gets the anthem

## File Changes

### `mtg-types` (new)
- `continuous.rs` — `ContinuousEffect`, `ContinuousEffectType`, `EffectTarget`, `EffectDuration`, `EffectiveStats`

### `mtg-engine` (new)
- `effects.rs` — `calculate_effective_stats()`, layer application, `register_static_effects()`, `remove_effects_from_source()`, `cleanup_end_of_turn_effects()`

### `mtg-engine` (modified)
- `game.rs` — add `continuous_effects` and `next_timestamp` fields
- `sba.rs` — use `calculate_effective_stats()`
- `combat.rs` — use `EffectiveStats` for power/keywords
- `resolve.rs` — Pump creates ContinuousEffect; SourcePower uses effective stats
- `action.rs` — register/remove effects on permanent ETB/leave

### `mtg-types` (modified)
- `object.rs` — remove `power_modifier`, `toughness_modifier`

### `mtg-cards` (modified)
- `db.rs` — add Control Magic, Glorious Anthem, Archetype of Courage, Humility, Battlegrowth

### Unchanged
- `turn.rs`, `priority.rs`, `triggers.rs`, `stack.rs`, `prompt.rs`

## Test Scenarios

- **Layer 7c basic:** Giant Growth on 2/2 → effective 5/5 (rule 613.4c)
- **Layer 7d counters:** +1/+1 counter on 2/2 → effective 3/3 (rule 613.4d)
- **Layer 7c + 7d interaction:** Giant Growth + counter on 2/2 → 6/6 (rule 613 ordering)
- **Layer 7b setting:** Humility on 5/5 → effective 0/1 (rule 613.4b)
- **Layer 7b + 7c:** Humility + Anthem → 1/2 (rule 613 layer ordering)
- **Layer 6 remove abilities:** Humility removes flying from flyer (rule 613.3)
- **Layer 2 control:** Control Magic changes controller (rule 613.2)
- **Layer 2 + 7c:** Stolen creature gets anthem buff from new controller (rule 613 interaction)
- **End-of-turn cleanup:** Pump effect expires at cleanup step
- **Static effect registration:** Anthem enters, all creatures gain +1/+1 immediately
- **Static effect removal:** Anthem leaves, creatures lose +1/+1

## Success Criteria

This phase is complete when:
1. `calculate_effective_stats()` correctly applies layers 2, 6, 7a-7e
2. SBA, combat, and resolve all use `EffectiveStats` instead of raw card values
3. `power_modifier`/`toughness_modifier` removed from `GameObject`
4. Pump effects use the continuous effect system with end-of-turn cleanup
5. Static abilities auto-register on ETB and auto-remove on leave
6. Anthem effects work (Glorious Anthem gives all your creatures +1/+1)
7. Humility + Anthem interaction resolves correctly (1/2 no abilities)
8. Control-changing effects work (Control Magic)
9. All scenario tests pass with rule references
10. All existing tests continue to pass
