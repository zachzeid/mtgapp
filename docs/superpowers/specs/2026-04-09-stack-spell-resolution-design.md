# Stack & Spell Resolution — Design Spec

**Date:** 2026-04-09
**Status:** Draft
**Scope:** Stack item model, spell casting, ability activation, effect resolution, triggered abilities with APNAP ordering, engine prompts for player choices
**Depends on:** Phase 1 (complete) — types, game state, turn structure, priority, SBAs, zones, mana, combat

## Overview

This phase makes the game playable. Currently the engine supports PlayLand, PassPriority, and Concede. After this phase, players can cast spells, activate abilities, respond to each other, and triggered abilities fire automatically with correct MTG rules ordering.

## Stack Item Model

The stack changes from `Vec<GameObjectId>` to `Vec<StackItem>`:

```rust
pub struct StackItemId(pub u64);

pub struct StackItem {
    pub id: StackItemId,
    pub kind: StackItemKind,
    pub controller: PlayerId,
    pub targets: Vec<Target>,
    pub source: GameObjectId,
}

pub enum StackItemKind {
    Spell {
        object_id: GameObjectId,  // the card in the Stack zone
        effect: Effect,
    },
    ActivatedAbility {
        ability_index: usize,
        effect: Effect,
    },
    TriggeredAbility {
        trigger: TriggerCondition,
        effect: Effect,
    },
}
```

`StackItemId` is a unique `u64` wrapper, allocated from `GameState.next_stack_item_id`. Spells move to the Stack zone (getting a new `GameObjectId` per zone transition rules). Abilities only create a `StackItem` — no zone change for the source permanent.

## Spell Casting

`Action::CastSpell(obj_id, targets)` flow:

1. Validate priority — player must have priority
2. Validate timing — instants and flash anytime with priority; sorceries/creatures/etc. only at sorcery speed (main phase, empty stack, active player)
3. Validate the card is in hand (or command zone for commanders)
4. Validate targets against the spell's `TargetSpec`
5. Move card from hand to Stack zone (new `GameObjectId`)
6. Pay mana cost via `mana::pay_mana_cost`. For commanders, add `{2}` per `times_cast_from_command`
7. Push `StackItem::Spell` onto the stack
8. Emit `GameEvent::SpellCast`
9. Reset priority passes — caster retains priority

## Ability Activation

`Action::ActivateAbility(obj_id, ability_index, targets)` flow:

1. Validate priority
2. Validate the object is on the battlefield and the ability exists
3. Validate targets
4. **Mana ability check:** if the effect is `Effect::AddMana`, resolve immediately without using the stack. Apply the effect, return. No stack item created.
5. Pay costs: mana + tap (if `tap_cost`) + additional costs (sacrifice, discard, pay life, etc.)
6. Push `StackItem::ActivatedAbility` onto the stack
7. Emit `GameEvent::AbilityActivated`
8. Reset priority passes

## Stack Resolution

When all players pass priority with items on the stack:

1. Pop the top `StackItem`
2. **Re-validate targets:** targets may have become illegal since casting. If all targets are illegal, the spell/ability is "countered by game rules" — spells go to graveyard, abilities just vanish. If some targets are illegal but at least one is legal, resolve with legal targets only.
3. **Execute the effect** via `resolve_effect(state, &effect, &context)`. The `ResolutionContext` carries: source `GameObjectId`, controller `PlayerId`, resolved targets `Vec<Target>`.
4. **Emit events** as effects execute — push `GameEvent` values onto `GameState.pending_events`.
5. **For spells:** move the card from Stack zone to graveyard.
6. **Post-resolution loop:**
   - Run SBA loop (existing)
   - Check triggered abilities against `pending_events`
   - APNAP-order triggers onto the stack
   - Clear `pending_events`
   - If SBAs produced new events, check triggers again
   - Repeat until no new triggers fire
7. Give active player priority

## Effect Resolution

`resolve_effect(state, effect, context) -> Result<(), GameError>` pattern-matches on the `Effect` enum. Initial implementation covers:

| Effect | What it does |
|--------|-------------|
| `Damage` | Mark damage on creatures, reduce player life. Emit `DamageDealt`. |
| `Destroy` | Move permanent to graveyard (unless indestructible). Emit `ObjectDied`. |
| `DrawCards` | Draw N cards via `zones::draw_card`. Emit `CardDrawn` per card. |
| `GainLife` | Add to player life. Emit `LifeGained`. |
| `LoseLife` | Subtract from player life. Emit `LifeLost`. |
| `Pump` | Add power/toughness modifiers to target. Duration tracked for end-of-turn cleanup. |
| `Counter` | Remove target stack item. Spell goes to graveyard. |
| `Sequence` | Execute each sub-effect in order. |
| `Exile` | Move to exile zone. |
| `ReturnToHand` | Move to hand. |
| `Discard` | Move from hand to graveyard. Does NOT emit `ObjectDied` — dying means battlefield-to-graveyard only (rule 700.4). A future `CardDiscarded` event can be added when discard triggers are needed. |
| `Tap` / `Untap` | Set tapped state. Emit `ObjectTapped` / `ObjectUntapped`. |
| `AddMana` | Add mana to player pool. |
| `PutCounters` / `RemoveCounters` | Modify counters on target. |
| `NoEffect` | Do nothing. |

Other variants (`CreateToken`, `Search`, `Shuffle`, `ForEach`, `Modal`, `Conditional`) return `GameError::NotYetImplemented` — they'll be added as cards need them.

## Game Events

Events are emitted during effect resolution and SBA processing. Stored in `GameState.pending_events: Vec<GameEvent>`.

```rust
pub enum GameEvent {
    ObjectEnteredBattlefield { object_id: GameObjectId, controller: PlayerId },
    ObjectDied { object_id: GameObjectId, card_id: CardId, owner: PlayerId },
    DamageDealt { source: GameObjectId, target: Target, amount: u32, is_combat: bool },
    LifeGained { player: PlayerId, amount: u32 },
    LifeLost { player: PlayerId, amount: u32 },
    SpellCast { object_id: GameObjectId, controller: PlayerId },
    AbilityActivated { source: GameObjectId, controller: PlayerId },
    CardDrawn { player: PlayerId },
    ObjectTapped { object_id: GameObjectId },
    ObjectUntapped { object_id: GameObjectId },
}
```

Events are consumed by the trigger checking system after each resolution/SBA pass, then cleared.

## Triggered Abilities

### Trigger Matching

After SBAs complete, scan `pending_events` against all `TriggeredAbility` definitions on permanents on the battlefield. A `TriggerCondition` matches against specific `GameEvent` variants:

| TriggerCondition | Matches GameEvent |
|-----------------|-------------------|
| `EntersBattlefield(filter)` | `ObjectEnteredBattlefield` where object matches filter |
| `Dies(filter)` | `ObjectDied` where object matches filter |
| `DealsCombatDamage` | `DamageDealt` where source is this permanent and `is_combat` |
| `DealsDamageToPlayer` | `DamageDealt` where source is this permanent and target is a player |
| `BeginningOfUpkeep` | (checked at step transition, not via events) |
| `BeginningOfEndStep` | (checked at step transition, not via events) |
| `CastSpell(filter)` | `SpellCast` where object matches filter |
| `DrawCard` | `CardDrawn` |
| `GainLife` | `LifeGained` |
| `LoseLife` | `LifeLost` |

"Dies" triggers check from the graveyard — the ability's source has already moved there when the trigger is checked, but the event records what happened.

### APNAP Ordering (Rule 603.3b)

When multiple triggered abilities fire simultaneously:

1. Collect all pending triggers as `PendingTrigger { source, controller, ability, effect }`
2. Group by controller
3. **Active player's triggers first:** they choose the order their triggers go on the stack (if multiple). Engine prompts via `PromptKind::OrderTriggers` if the player has 2+ triggers.
4. **Next player in turn order**, same process
5. Continue for all players

Result: active player's triggers are on the bottom of the stack (resolve last), last player's triggers are on top (resolve first). Within each player's group, they chose the order.

### Trigger Chains

Resolving a triggered ability may cause effects that trigger more abilities. The system handles this naturally:

1. Resolve trigger → emit events → SBA → check for new triggers → put on stack → give priority
2. Players pass → resolve next trigger → same cycle
3. This continues until the stack is empty

The only special case: putting triggers on the stack does NOT itself trigger "whenever you cast a spell" effects (putting a triggered ability on the stack is not casting).

## Engine Prompts

When the engine needs a player decision mid-resolution or during trigger ordering:

```rust
pub struct EnginePrompt {
    pub player: PlayerId,
    pub kind: PromptKind,
}

pub enum PromptKind {
    OrderTriggers(Vec<PendingTrigger>),
    ChooseTargets { ability: PendingTrigger, spec: TargetSpec },
    LegendaryChoice { name: String, options: Vec<GameObjectId> },
}

pub struct PendingTrigger {
    pub source: GameObjectId,
    pub controller: PlayerId,
    pub trigger: TriggerCondition,
    pub effect: Effect,
}
```

`GameState` gets `pub prompt: Option<EnginePrompt>`. When set:
- The only legal action is `Action::MakeChoice` from the prompted player
- All other actions return `GameError::ChoiceRequired`
- After the choice is submitted, the engine validates it, clears the prompt, and continues the interrupted operation

This also solves the legendary rule from phase 1: SBA processing now prompts the player instead of skipping.

## New Error Variant

Add to `GameError`:
```rust
NotYetImplemented(String),  // for unimplemented Effect variants
```

## File Changes

### `mtg-types` (new files)
- `stack.rs` — `StackItemId`, `StackItem`, `StackItemKind`
- `event.rs` — `GameEvent` enum
- `prompt.rs` — `EnginePrompt`, `PromptKind`, `PendingTrigger`

### `mtg-engine` (new files)
- `stack.rs` — spell casting validation, ability activation, mana ability detection
- `resolve.rs` — effect resolution engine
- `triggers.rs` — event scanning, trigger matching, APNAP ordering, trigger chain loop

### `mtg-engine` (modified files)
- `game.rs` — `GameState.stack` type changes, add `pending_events`, `prompt`, `next_stack_item_id`
- `action.rs` — add `CastSpell`, `ActivateAbility`, `MakeChoice` handlers; update `handle_pass_priority` to call stack resolution
- `priority.rs` — no structural changes

### `mtg-cards` (modified)
- `db.rs` — add test cards with triggered abilities (ETB draw, dies trigger, etc.)

### `mtg-cli` (modified)
- `input.rs` — show castable spells, activatable abilities, handle prompts
- `display.rs` — render stack items

### Unchanged
- `turn.rs`, `combat.rs`, `zones.rs`, `mana.rs`, `sba.rs`, `clippy.toml`, CI

## Test Scenarios

Each references specific MTG rules:

- **Casting a creature** (rule 601): cast from hand, pay mana, goes on stack, resolves to battlefield
- **Casting an instant in response** (rule 601.2): instant on top of creature spell, resolves first
- **Sorcery timing restriction** (rule 307.1): sorcery only at sorcery speed, error otherwise
- **Flash bypasses timing** (rule 702.8): creature with flash cast at instant speed
- **Counterspell** (rule 701.5): counter target spell, spell goes to graveyard without resolving
- **Illegal targets on resolution** (rule 608.2b): target dies before spell resolves, spell fizzles
- **Mana abilities don't use stack** (rule 605.3): tap land for mana resolves immediately
- **ETB triggered ability** (rule 603.6a): creature enters, trigger fires, goes on stack
- **Dies trigger** (rule 603.6c): creature dies, trigger fires
- **APNAP ordering** (rule 603.3b): multiple triggers, active player's on bottom
- **Trigger chain** (rule 603.3): resolving trigger causes another trigger
- **Commander tax** (rule 903.8): commander costs {2} more each time cast from command zone
- **Player choice for trigger ordering** (rule 603.3b): prompted when player has 2+ simultaneous triggers
- **Activated ability** (rule 602): pay cost, ability on stack, resolves
- **Legendary rule with prompt** (rule 704.5j): player chooses which to keep

## Success Criteria

This phase is complete when:
1. Players can cast creatures and they resolve to the battlefield
2. Players can cast instants/sorceries with effects (damage, draw, pump) that resolve
3. Players can respond to spells with instants (stack ordering works)
4. Counterspell works (counter target spell)
5. Mana abilities resolve immediately without using the stack
6. ETB and dies triggers fire and resolve correctly
7. APNAP ordering works for simultaneous triggers
8. Engine prompts work for trigger ordering and legendary rule
9. All scenario tests pass with rule number references
10. CLI shows castable spells, stack contents, and handles prompts
