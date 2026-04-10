# Combat Polish — Design Spec

**Date:** 2026-04-09
**Status:** Draft
**Scope:** Wire DeclareAttackers, DeclareBlockers, OrderBlockers into action dispatch. Automatic combat damage resolution. First strike/double strike dynamic step insertion. CombatState on GameState. CLI combat UI.
**Depends on:** Phases 1-5 (all engine systems)

## Overview

The combat module has all the building blocks (`can_attack`, `can_block`, `validate_menace`, `calculate_combat_damage`, `apply_combat_damage`, `tap_attackers`) but none of them are reachable through `apply_action`. The `DeclareAttackers`, `DeclareBlockers`, and `OrderBlockers` actions fall through to `IllegalAction`. This phase wires everything together so the CLI can play actual combat.

## GameState Changes

Add `pub combat_state: Option<CombatState>` to `GameState`. Set to `None` outside combat. Created when attackers are declared, cleared at EndCombat step.

## Action Handlers

### DeclareAttackers (rule 508)

Legal only during `Step::DeclareAttackers` by the active player. The action carries `Vec<(GameObjectId, AttackTarget)>`.

1. Validate each attacker via `can_attack()` (uses EffectiveStats for keyword checks)
2. Validate all attack targets are legal (opponent players or their planeswalkers)
3. Tap attackers via `tap_attackers()` (vigilance creatures don't tap)
4. Create `CombatState { attackers, blockers: vec![], blocker_order: HashMap::new() }`
5. Store on `state.combat_state`
6. Reset priority — active player retains priority after declaring

An empty attacker list is legal (choosing not to attack). Combat still proceeds through remaining steps.

### DeclareBlockers (rule 509)

Legal only during `Step::DeclareBlockers` by each defending player (in 2-player, that's the non-active player). The action carries `Vec<(GameObjectId, GameObjectId)>` — each pair is (blocker, attacker it blocks).

1. Validate each blocker via `can_block()` (flying/reach checks via EffectiveStats)
2. Validate menace via `validate_menace()`
3. Store blockers on `state.combat_state`
4. Reset priority

An empty blocker list is legal (choosing not to block).

### OrderBlockers (rule 510.1c)

When an attacker is blocked by 2+ creatures, the attacking player must order the blockers for damage assignment. Legal during `Step::DeclareBlockers` after blockers are declared, prompted via `EnginePrompt`.

For simplicity in this phase: if any attacker has 2+ blockers, the engine auto-orders them (by GameObjectId). Full player-choice ordering can be added later.

## Combat Damage Resolution

Combat damage is NOT a player action — it happens automatically when all players pass during the CombatDamage (or FirstStrikeDamage) step.

In `handle_pass_priority`, when all pass and the current step is `CombatDamage` or `FirstStrikeDamage`:

1. Get `combat_state` from GameState
2. Call `calculate_combat_damage(state, &combat_state)` to get damage assignments
3. For FirstStrikeDamage: only include creatures with first strike or double strike
4. Call `apply_combat_damage(state, &assignments)` to apply damage, emit events
5. Run SBAs (creatures die from lethal damage)
6. Run trigger check
7. Advance to next step

## First Strike / Double Strike

Dynamic step routing in `advance_step()`:

When advancing from `DeclareBlockers`:
- Check if any creature in combat has first strike or double strike (via EffectiveStats)
- If yes: go to `FirstStrikeDamage`
- If no: go to `CombatDamage`

During `FirstStrikeDamage` resolution:
- Only creatures with first strike or double strike deal damage
- After resolution, advance to `CombatDamage`

During `CombatDamage` resolution:
- Creatures WITHOUT first strike deal damage (they haven't dealt damage yet)
- Creatures WITH double strike deal damage again (they deal damage in both steps)
- Creatures with ONLY first strike do NOT deal damage again

## EndCombat Cleanup

When advancing to or through `EndCombat`:
- Clear `state.combat_state = None`
- Proceed normally

## CLI Changes

### Display
- During combat, show declared attackers and their targets
- Show declared blockers

### Input
- During DeclareAttackers step: show eligible attackers, accept `a <id> p<player>` syntax
- During DeclareBlockers step: show eligible blockers, accept `b <blocker_id> <attacker_id>` syntax
- `d` to submit declarations (done declaring)

## File Changes

### Modified
- `game.rs` — add `combat_state: Option<CombatState>`
- `action.rs` — add DeclareAttackers, DeclareBlockers handlers; combat damage auto-resolution in handle_pass_priority
- `priority.rs` — dynamic first strike routing in advance_step
- `combat.rs` — add helper `has_first_or_double_strike()`, `filter_first_strike_damage()`
- `cli/input.rs` — combat action prompts
- `cli/display.rs` — show combat state

### New
- `crates/mtg-engine/tests/combat_actions.rs` — scenario tests

## Test Scenarios

- Declare attackers with valid creatures, verify tapped
- Declare attackers with summoning-sick creature, verify error
- Declare blockers, verify flying check via EffectiveStats
- Combat damage resolves automatically when both pass
- Unblocked creature deals damage to player
- Blocked creature and blocker exchange damage
- First strike kills blocker before it deals damage
- Double strike deals damage in both steps
- No first strikers: FirstStrikeDamage step skipped
- Empty attackers/blockers are legal

## Success Criteria

1. Players can declare attackers via Action::DeclareAttackers
2. Players can declare blockers via Action::DeclareBlockers
3. Combat damage resolves automatically (not via player action)
4. First strike/double strike dynamic step works correctly
5. Creatures die from combat damage (SBAs fire after damage)
6. CLI shows combat state and accepts attacker/blocker declarations
7. All existing tests continue to pass
