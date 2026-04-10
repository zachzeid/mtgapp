# Replacement Effects — Design Spec

**Date:** 2026-04-09
**Status:** Draft
**Scope:** Replacement effect framework, commander zone replacement, ETB replacements (enters tapped, enters with counters), damage prevention hook
**Depends on:** Phases 1-4 (types, stack, continuous effects, testing infrastructure)

## Overview

Replacement effects modify events as they happen — "if X would happen, Y happens instead." They do NOT use the stack and cannot be responded to (rule 614.1). This phase builds the framework for registering and applying replacement effects, then implements the three most impactful categories: commander zone replacement, ETB modifications, and the damage prevention hook.

## Replacement Effect Model

```rust
pub struct ReplacementEffect {
    pub source: GameObjectId,
    pub replacement: ReplacementType,
    pub duration: EffectDuration,  // reused from continuous.rs
}

pub enum ReplacementType {
    /// Zone change: "if this would go to zone X, go to zone Y instead"
    RedirectZone {
        affected: ZoneChangeFilter,
        new_destination: Zone,
    },
    /// ETB: "enters the battlefield tapped"
    EntersTapped {
        affected: ETBFilter,
    },
    /// ETB: "enters the battlefield with N counters"
    EntersWithCounters {
        affected: ETBFilter,
        counter_type: CounterType,
        count: u32,
    },
    /// Damage prevention: "prevent all damage that would be dealt to X"
    PreventDamage {
        affected: DamageFilter,
    },
    /// Commander zone choice (rule 903.9): owner may redirect to command zone
    CommanderZoneChoice {
        commander_card_id: CardId,
        owner: PlayerId,
    },
}

pub struct ZoneChangeFilter {
    pub object: Option<GameObjectId>,  // specific object, or None for any
    pub original_destination: Zone,     // graveyard, exile, etc.
}

pub enum ETBFilter {
    Source,                             // "this permanent enters..."
    Matching(CardFilter),              // "creatures you control enter..."
}

pub struct DamageFilter {
    pub target: Option<GameObjectId>,  // specific permanent, or None for "you"
    pub target_player: Option<PlayerId>,
}
```

`GameState` gets `pub replacement_effects: Vec<ReplacementEffect>`.

## Hook Points

### Zone Change Hook — `check_zone_replacement()`

Called at the top of `move_object()` before any zone transition executes:

```rust
pub enum ZoneReplacementResult {
    Proceed(Zone),                  // continue with this destination (possibly changed)
    NeedsPrompt(EnginePrompt),     // commander choice — caller sets prompt and returns
    Cancelled,                     // replacement prevents the move entirely
}
```

1. Collect all `ReplacementType::RedirectZone` and `CommanderZoneChoice` effects that match this object and destination
2. If none match, return `Proceed(original_destination)`
3. If exactly one matches, apply it (change destination or prompt)
4. If multiple match, the affected object's controller chooses — return `NeedsPrompt`

**Commander zone choice flow:** When a commander would go to graveyard or exile:
1. `check_zone_replacement` detects the `CommanderZoneChoice` match
2. Returns `NeedsPrompt` with a `PromptKind::CommanderZoneChoice` prompt
3. `move_object` sets the prompt on GameState and returns an error/special value
4. The game loop presents the choice to the owner
5. Owner submits `MakeChoice(ChooseYesNo(true))` to redirect, or `ChooseYesNo(false)` to let it go
6. The move completes with the chosen destination

### ETB Hook — `apply_etb_modifications()`

Called after a permanent enters the battlefield (after `move_object` completes, in `resolve_top_of_stack` and `handle_play_land`):

1. Check `ReplacementType::EntersTapped` — if matched, set `obj.tapped = true`
2. Check `ReplacementType::EntersWithCounters` — if matched, add counters to the object

These are applied immediately — no choice needed for single replacements.

### Damage Hook — `check_damage_replacement()`

Called at the top of `apply_damage()` in resolve.rs:

1. Check `ReplacementType::PreventDamage` matching this damage event
2. If matched, reduce damage to 0

This phase implements the hook point but only adds the `PreventDamage` variant — no test cards use it yet. The hook is ready for future damage prevention cards.

## Registration

### Commander Replacements

Auto-registered in `new_game()` for Commander format games. For each player with a commander:

```rust
ReplacementEffect {
    source: commander_object_id,
    replacement: ReplacementType::CommanderZoneChoice {
        commander_card_id,
        owner: player_id,
    },
    duration: EffectDuration::Permanent,
}
```

These persist for the entire game — they don't expire or get removed.

### Card-Based Replacements

Registered in `register_static_effects()` (existing function in effects.rs) alongside continuous effects. When a permanent enters with replacement-effect-producing static abilities, the corresponding `ReplacementEffect` is pushed to `state.replacement_effects`. Removed when the source leaves the battlefield.

For ETB self-replacements (Bojuka Bog "enters tapped"), the replacement is inherent to the card — checked during ETB based on the card's data, not from a registered ReplacementEffect. The simplest approach: `apply_etb_modifications()` checks the entering card's abilities/properties directly for self-ETB effects, and only uses `replacement_effects` for effects from OTHER permanents.

## Prompt Integration

Add to `PromptKind`:
```rust
CommanderZoneChoice {
    commander_name: String,
    commander_obj_id: GameObjectId,
    original_destination: Zone,
}
```

`handle_make_choice` in action.rs handles this: `ChooseYesNo(true)` → move to command zone, `ChooseYesNo(false)` → proceed to original destination.

## Test Cards

### Bojuka Bog (CardId 70) — Land
"Bojuka Bog enters the battlefield tapped."
Self-ETB replacement: enters tapped. Encoded as a property on the card or a static ability.

### Graypelt Refuge (CardId 71) — Land
"Graypelt Refuge enters the battlefield tapped. When Graypelt Refuge enters the battlefield, you gain 1 life."
Self-ETB tapped + triggered ability. Tests both systems together.

### Clockwork Beast (CardId 72) — Creature, {4}, 0/0
"Clockwork Beast enters the battlefield with four +1/+1 counters on it."
Self-ETB counter replacement. Without the counters, SBAs would kill it (0 toughness). The counters make it a 4/4.

## File Changes

### `mtg-types` (new)
- `replacement.rs` — `ReplacementEffect`, `ReplacementType`, `ZoneChangeFilter`, `ETBFilter`, `DamageFilter`, `ZoneReplacementResult`

### `mtg-types` (modified)
- `prompt.rs` — add `CommanderZoneChoice` to `PromptKind`
- `lib.rs` — add replacement module

### `mtg-engine` (new)
- `replacement.rs` — `check_zone_replacement()`, `check_damage_replacement()`, `apply_etb_modifications()`, `register_commander_replacements()`

### `mtg-engine` (modified)
- `game.rs` — add `replacement_effects` field, call `register_commander_replacements` in `new_game()`
- `zones.rs` — `move_object()` calls `check_zone_replacement()`
- `stack.rs` — `resolve_top_of_stack()` calls `apply_etb_modifications()` after permanent ETB
- `action.rs` — `handle_play_land()` calls `apply_etb_modifications()`; `handle_make_choice()` handles `CommanderZoneChoice`
- `effects.rs` — `register_static_effects()` also registers replacement effects from cards
- `lib.rs` — add replacement module

### `mtg-cards` (modified)
- `db.rs` — add Bojuka Bog, Graypelt Refuge, Clockwork Beast

### `mtg-engine/tests` (new)
- `replacement_effects.rs` — scenario tests

## Test Scenarios

- **Enters tapped** (rule 614.1c): Bojuka Bog enters tapped
- **Enters with counters** (rule 614.1c): Clockwork Beast enters as 4/4 (not killed by SBA)
- **ETB tapped + trigger** (rules 614 + 603): Graypelt Refuge enters tapped AND triggers life gain
- **Commander zone choice** (rule 903.9): Commander would die → owner prompted → chooses command zone → commander moves there with incremented tax
- **Commander declines** (rule 903.9): Commander would die → owner chooses no → commander goes to graveyard
- **No replacement**: Normal creature enters battlefield untapped with no counters

## Success Criteria

This phase is complete when:
1. Framework exists for registering and checking replacement effects at zone change, ETB, and damage hook points
2. Bojuka Bog enters tapped
3. Clockwork Beast enters with 4 +1/+1 counters (survives as 4/4)
4. Graypelt Refuge enters tapped and triggers life gain
5. Commander zone replacement prompts owner and works correctly (both yes and no)
6. Damage prevention hook exists (ready for future cards)
7. All existing tests continue to pass
