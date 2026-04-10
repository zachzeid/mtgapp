# Game Loop Polish + Testing Infrastructure — Design Spec

**Date:** 2026-04-09
**Status:** Draft
**Scope:** Full turn loop (untap/draw steps), golden file tests, property-based tests, CLAUDE.md update
**Depends on:** Phases 1-3 (types, stack/resolution, continuous effects)

## Overview

This phase closes out the remaining success criteria for sub-project 1. The game loop currently skips untap/draw steps. Golden file and property-based tests don't exist. CLAUDE.md needs updating to cover the stack and layer systems.

## Game Loop Polish

### Untap Step

When the turn advances to the Untap step, before moving to Upkeep:
- Untap all permanents controlled by the active player
- Clear summoning sickness for all creatures controlled by the active player (they've survived a full turn cycle)
- Empty mana pools for all players

New function: `execute_untap_step(state: &mut GameState)` in a new file `crates/mtg-engine/src/turn_actions.rs`.

### Draw Step

When the turn advances to the Draw step, before giving priority:
- Active player draws a card
- Skip the draw on the very first turn of the game (the player going first doesn't draw on turn 1 in 2-player; in multiplayer, all players draw on turn 1)

New function: `execute_draw_step(state: &mut GameState)` in the same file.

### Integration

In `priority::advance_step()` (or `action::handle_pass_priority`), when entering Untap or Draw steps, call the corresponding function. The Untap step has no priority — it executes and immediately advances to Upkeep. The Draw step executes the draw, then gives priority.

### CLI Fix

`main.rs` starts the game at `TurnPhase::beginning_of_turn()` and lets the turn system advance naturally, instead of jumping to PreCombatMain.

## Golden File Tests

### Structure

```rust
pub struct GoldenTest {
    pub name: String,
    pub description: String,
    pub seed: u64,
    pub deck_p1: Vec<CardId>,
    pub deck_p2: Vec<CardId>,
    pub actions: Vec<(PlayerId, Action)>,
    pub checkpoints: Vec<Checkpoint>,
}

pub struct Checkpoint {
    pub after_action: usize,  // check after this action index
    pub description: String,
    pub checks: Vec<StateCheck>,
}

pub enum StateCheck {
    PlayerLife(PlayerId, i32),
    BattlefieldCount(usize),
    HandSize(PlayerId, usize),
    LibrarySize(PlayerId, usize),
    StackEmpty,
    GameOver(bool),
    Winner(PlayerId),
}
```

### Test Files

3 golden tests as Rust code in `crates/mtg-engine/tests/golden/`:

1. **`land_and_pass.rs`**: Both players play lands and pass through a full turn. Verifies turn progression, land entering battlefield, turn advancing to next player.

2. **`bolt_duel.rs`**: Players cast Lightning Bolts at each other. Verifies spell casting, stack resolution, life total changes.

3. **`creature_combat.rs`**: Players cast creatures, then attack and block. Verifies creature ETB, combat damage, SBA creature death.

### Runner

A `run_golden_test()` function that:
1. Creates a game with the given seed and decks
2. Draws opening hands
3. Advances to main phase (or starts from beginning with the turn loop fix)
4. Replays each action via `apply_action()`
5. After each action, checks if there's a checkpoint at that index and verifies all StateChecks

## Property-Based Tests

Using `proptest` crate (already a dev-dependency). In `crates/mtg-engine/tests/property/invariants.rs`:

### Invariants

1. **Card conservation**: Total objects across all zones (library + hand + graveyard + battlefield + stack + exile + command) equals the starting count. No duplication, no loss.

2. **Single priority holder**: At most one player has priority at any time (or no one during non-priority steps).

3. **Valid controllers**: Every object on the battlefield has a controller that is an alive player.

4. **Non-negative life consistency**: If a player's life went below 0, SBAs should eventually mark them as lost.

5. **Stack consistency**: Every StackItem's source references an existing object (or the source may have left the zone — this is looser).

### Strategy

Generate random sequences of legal actions from a fixed starting state. Apply each action, then check invariants. Use `proptest`'s strategy combinators to generate `Vec<Action>` sequences of length 5-20.

## CLAUDE.md Update

Add sections for:
- Stack system overview (CastSpell → stack → resolve)
- Continuous effects layer system (7 layers, `calculate_effective_stats`)
- How to add a new keyword (which files to touch, test pattern)
- How to add a new card to the test database
- How to add a new Effect variant

## File Changes

### New files
- `crates/mtg-engine/src/turn_actions.rs` — `execute_untap_step()`, `execute_draw_step()`
- `crates/mtg-engine/tests/golden/mod.rs` — golden test runner
- `crates/mtg-engine/tests/golden/land_and_pass.rs`
- `crates/mtg-engine/tests/golden/bolt_duel.rs`
- `crates/mtg-engine/tests/golden/creature_combat.rs`
- `crates/mtg-engine/tests/property/mod.rs`
- `crates/mtg-engine/tests/property/invariants.rs`

### Modified files
- `crates/mtg-engine/src/lib.rs` — add turn_actions module
- `crates/mtg-engine/src/action.rs` — call untap/draw step functions during turn advancement
- `crates/mtg-cli/src/main.rs` — start from beginning_of_turn instead of PreCombatMain
- `CLAUDE.md` — comprehensive update

## Success Criteria

This phase is complete when:
1. Untap step untaps permanents and clears summoning sickness
2. Draw step draws a card (skipping turn 1 for first player in 2-player)
3. CLI plays a full game from beginning of turn 1 (not jumping to main phase)
4. 3 golden file tests pass (land-and-pass, bolt-duel, creature-combat)
5. Property-based tests verify card conservation, priority, and controller invariants
6. CLAUDE.md documents stack system, layer system, and how to add keywords/cards/effects
7. All existing tests continue to pass
