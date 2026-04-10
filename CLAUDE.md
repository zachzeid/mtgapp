# CLAUDE.md — MTG Arena Rules Engine

## What This Is

A Rust-based MTG game rules engine. Sub-project 1 of 6 in the MTG Arena webapp.
Standalone library + CLI harness. No UI, no networking, no AI.

## Architecture Rules

- **Dependency layering is enforced by Cargo.toml:**
  - `mtg-types` (Layer 0): Pure data types, ZERO internal dependencies
  - `mtg-engine` (Layer 1): Game logic, depends ONLY on `mtg-types`
  - `mtg-cards` (Layer 2): Card database, depends ONLY on `mtg-types`
  - `mtg-cli` (Layer 3): CLI harness, depends on all crates
  - `mtg-engine` and `mtg-cards` CANNOT depend on each other
- No `unwrap()` in library code — use `Result` and `?` operator
- No `unsafe` blocks without explicit justification in a comment
- Prefer enums over strings for all categorical values
- All public types must derive `Debug, Clone, Serialize, Deserialize`
- Functions that modify game state return `Result<GameState, GameError>`
- Keep functions under 50 lines — extract helpers for complex logic
- Comments explain "why", not "what"

## Engine Design

The engine is a pure state machine:
```
GameState + Action → Result<GameState, GameError>
```

- **Deterministic**: same state + same action = same result (seeded PRNG)
- **Immutable transitions**: old state preserved, new state returned
- **Serializable**: full game state serializes to JSON via serde
- **Validating**: rejects illegal actions with descriptive `GameError`, never panics

### The Stack

Spells and abilities go on the stack (`Vec<StackItem>`) when cast/activated. The stack is LIFO — last item on resolves first. When all players pass priority with items on the stack, the top item resolves via `resolve_effect()`.

**StackItem** has three kinds:
- `Spell { object_id, effect }` — a card being cast (card moves to Stack zone)
- `ActivatedAbility { ability_index, effect }` — a permanent's ability
- `TriggeredAbility { trigger, effect }` — fires automatically from GameEvents

**Mana abilities** (Effect::AddMana) bypass the stack entirely — they resolve immediately.

### Continuous Effects & Layer System

The engine recalculates all P/T, keywords, and controller values on demand using MTG's 7-layer system (rule 613). Call `effects::calculate_effective_stats(state, obj_id)` to get the effective power, toughness, controller, and keywords for any permanent.

**Layers implemented:**
| Layer | What it does | Example |
|-------|-------------|---------|
| 2 | Control-changing | Control Magic |
| 6 | Ability add/remove | Humility, Archetype of Courage |
| 7b | P/T setting | Humility (sets to 0/1) |
| 7c | P/T modification | Giant Growth, Glorious Anthem |
| 7d | P/T from counters | +1/+1 counters |

Within each layer, effects apply in timestamp order. Effects are stored in `GameState.continuous_effects: Vec<ContinuousEffect>`.

**Lifecycle:** Static abilities auto-register on ETB via `register_static_effects()`. Effects auto-remove when their source leaves the battlefield. EndOfTurn effects are cleaned up at the Cleanup step.

### Triggered Abilities

GameEvents are emitted during effect resolution (damage, ETB, dies, etc.). After each resolution, `check_triggers()` scans events against triggered abilities on the battlefield. Matching triggers are put on the stack in APNAP order (active player first, rule 603.3b).

### Engine Prompts

When the engine needs a player choice (e.g., ordering multiple triggers, legendary rule), it sets `GameState.prompt = Some(EnginePrompt)`. The only legal action while a prompt is active is `Action::MakeChoice`.

## How To Add a New Keyword

1. Add the variant to `KeywordAbility` enum in `crates/mtg-types/src/ability.rs`
2. Add the engine checkpoint in the appropriate module:
   - Combat keywords: `crates/mtg-engine/src/combat.rs` (in `can_attack`, `can_block`, `calculate_combat_damage`)
   - These functions use `EffectiveStats` from `calculate_effective_stats()`, so the keyword will automatically be affected by the layer system
3. Add test cards using the keyword to `crates/mtg-cards/src/db.rs`
4. Add scenario tests in `crates/mtg-engine/tests/`
5. Update `docs/rules/keywords.md`

## How To Add a New Card

Add to `CardDatabase::with_test_cards()` in `crates/mtg-cards/src/db.rs`:

- Simple creature: use `simple_creature(id, name, cost, power, toughness, colors, keywords)`
- Spell with effect: create a `Card` with `AbilityDef::Activated(ActivatedAbility { ... })` in its abilities
- Card with triggered ability: use `AbilityDef::Triggered(TriggeredAbility { trigger, effect, target })`
- Card with static ability: use `AbilityDef::Static(StaticAbility { effect, condition })`

## How To Add a New Effect Variant

1. Add the variant to `Effect` enum in `crates/mtg-types/src/effect.rs`
2. Add the resolution handler in `resolve_effect()` in `crates/mtg-engine/src/resolve.rs`
3. If the effect emits events, add the `GameEvent` variant in `crates/mtg-types/src/event.rs`
4. If triggered abilities should fire on this event, add matching in `crates/mtg-engine/src/triggers.rs`

## Testing Mandate

- Every new rule implementation MUST include a scenario test in `crates/mtg-engine/tests/`
- Every scenario test MUST reference the specific MTG comprehensive rule number in a comment
- Every new keyword MUST have interaction tests with existing keywords
- Property-based tests in `crates/mtg-engine/tests/property_tests.rs` verify core invariants
- Golden file tests in `crates/mtg-engine/tests/golden.rs` replay full game sequences

## Running

```bash
# Full local CI check
./scripts/check.sh

# Run all tests
cargo test --all

# Run specific test suites
cargo test --test golden              # Golden file tests
cargo test --test property_tests      # Property-based tests
cargo test --test continuous_effects  # Layer system tests
cargo test --test combat              # Combat tests
cargo test --test stack_resolution    # Stack tests
cargo test --test triggered           # Trigger tests

# Run with output
cargo test --all -- --nocapture

# Clippy
cargo clippy --all-targets --all-features -- -D warnings
```
