# MTG Rules Engine — Sub-project 1 Design Spec

**Date:** 2026-04-09
**Status:** Draft
**Scope:** Rust-based MTG game rules engine with CLI test harness

## Overview

A comprehensive MTG rules engine implemented in Rust, covering the full game rules across all formats. This is Sub-project 1 of 6 in the larger MTG Arena webapp. It delivers a standalone Rust library and CLI harness — no UI, no networking, no AI.

The project follows **harness engineering** principles: the repository structure, CI pipeline, linting, documentation, and testing strategy are first-class deliverables that constrain AI agents into producing correct, regression-free Rust code.

## Context: Larger Project

The full MTG Arena webapp includes:

| Sub-project | Description | Depends on |
|-------------|-------------|------------|
| **1. Rules Engine** (this spec) | Rust game logic library + CLI | — |
| 2. Card Database | MTGJSON + Scryfall ingestion, REST API | types from #1 |
| 3. Game Server | WebSocket server, lobbies, matchmaking | engine from #1 |
| 4. AI Agent | LLM-powered player, multi-provider, commentator | engine from #1 |
| 5. Deck Builder UI | React visual builder + AI advisor | card DB from #2 |
| 6. Game UI | React game board, multiplayer real-time view | server from #3 |

Key decisions made for the full project:
- **Full MTG rules** — not simplified or abstracted
- **Multi-format** — Standard, Modern, Pioneer, EDH, etc.
- **Up to 4 players** — full multiplayer for EDH
- **LLM AI** — multi-provider (default Anthropic), user-selectable model
- **AI visibility** — toggleable player thoughts + toggleable commentator AI
- **Connectivity** — local hot-seat + online real-time (WebSocket)
- **Tech stack** — Rust backend, React/TypeScript frontend
- **Deployment** — cloud-hosted SaaS
- **Card data** — MTGJSON (bulk local) + Scryfall (images, rulings, prices)
- **Methodology** — harness engineering (AI writes code, human designs constraints)

## Repository Structure

```
mtg-arena/
├── CLAUDE.md                    # Master agent instructions
├── AGENTS.md                    # Role-specific agent guidance
├── rust-toolchain.toml          # Pinned Rust version
├── clippy.toml                  # Strict lint config
├── .cargo/config.toml           # Build settings
├── deny.toml                    # cargo-deny: dependency auditing
│
├── crates/
│   ├── mtg-types/               # Layer 0: Pure types, zero deps
│   │   ├── src/
│   │   │   ├── card.rs          # Card, ManaCost, Color, Type
│   │   │   ├── zone.rs          # Library, Hand, Battlefield, etc.
│   │   │   ├── player.rs        # Player, Life, ManaPool
│   │   │   ├── ability.rs       # Activated, Triggered, Static
│   │   │   └── mod.rs
│   │   └── Cargo.toml
│   │
│   ├── mtg-engine/              # Layer 1: Game logic, depends on types only
│   │   ├── src/
│   │   │   ├── game.rs          # GameState, turn structure
│   │   │   ├── stack.rs         # The stack, priority, resolution
│   │   │   ├── combat.rs        # Combat phases, damage calculation
│   │   │   ├── mana.rs          # Mana payment, cost calculation
│   │   │   ├── zones.rs         # Zone transitions, object identity
│   │   │   ├── effects.rs       # Continuous effects, 7-layer system
│   │   │   ├── abilities.rs     # Keyword resolution, triggered/activated
│   │   │   ├── lua_sandbox.rs   # Lua scripting for edge-case cards
│   │   │   └── mod.rs
│   │   └── Cargo.toml
│   │
│   ├── mtg-cards/               # Layer 2: Card database, depends on types only
│   │   ├── src/
│   │   │   ├── db.rs            # Card lookup, search
│   │   │   ├── parser.rs        # MTGJSON/Scryfall ingest
│   │   │   └── mod.rs
│   │   └── Cargo.toml
│   │
│   └── mtg-cli/                 # Layer 3: CLI test harness
│       ├── src/main.rs          # Interactive game runner
│       └── Cargo.toml
│
├── scripts/
│   ├── cards/                   # Lua card scripts for edge-case cards
│   │   └── README.md
│   ├── check.sh                 # Full CI check locally
│   └── import-cards.sh          # Card data import (sub-project 2)
│
├── tests/
│   ├── integration/             # Cross-crate integration tests
│   ├── golden/                  # Golden file tests (game replays as JSON)
│   ├── scenarios/               # Rule scenario tests (one file per rule section)
│   └── fixtures/                # Test card data, game states
│
├── docs/
│   ├── architecture.md          # Dependency graph, design decisions
│   ├── rules/                   # MTG comprehensive rules reference
│   │   ├── turn-structure.md
│   │   ├── stack-and-priority.md
│   │   ├── combat.md
│   │   ├── continuous-effects.md
│   │   ├── zones.md
│   │   ├── keywords.md
│   │   └── targeting.md
│   └── superpowers/specs/       # Design specs (this file)
│
└── .github/workflows/
    └── ci.yml                   # CI pipeline
```

### Dependency Layering (Mechanically Enforced)

```
mtg-cli (Layer 3)
  ↓ depends on
mtg-engine (Layer 1)    mtg-cards (Layer 2)
  ↓ both depend on ↓
mtg-types (Layer 0)
```

- `mtg-types` has ZERO internal dependencies — pure data types only
- `mtg-engine` depends only on `mtg-types` (and `rlua` for Lua sandbox)
- `mtg-cards` depends only on `mtg-types` (and serde for parsing)
- `mtg-engine` and `mtg-cards` CANNOT depend on each other
- `mtg-cli` depends on all crates (it's the integration point)

This is enforced by `Cargo.toml` — an agent cannot violate it without a compile error.

## Core Type System (`mtg-types`)

### Key Types

**Color & Mana**
- `Color` enum: `{White, Blue, Black, Red, Green}`
- `ManaCost`: parsed from MTG notation like `{2}{U}{G}`. Stores generic + colored components.
- `ManaPool`: tracks available mana per color + colorless

**Cards**
- `CardType` enum: `{Land, Creature, Instant, Sorcery, Enchantment, Artifact, Planeswalker, Battle}`
- `Supertype` enum: `{Basic, Legendary, Snow, World}`
- `Card`: the card definition (immutable template) — name, mana cost, types, subtypes, oracle text, power/toughness, abilities, color identity, format legality
- `CardId`: unique identifier for a card definition

**Game Objects**
- `GameObjectId`: unique ID for every object in the game. When a card changes zones, it gets a new `GameObjectId` — this is how MTG's "new object" rule works. An aura tracking an old ID automatically loses its target.
- `GameObject`: a card instance in a specific zone — wraps a `CardId` with zone-specific state (counters, attachments, tapped status, damage marked, etc.)

**Zones**
- `Zone` enum: `{Library, Hand, Battlefield, Graveyard, Stack, Exile, Command}`
- Each player owns their own Library, Hand, Graveyard
- Battlefield, Stack, Exile, Command are shared (but objects have controllers)

**Players**
- `PlayerId`: unique player identifier
- `Player`: life total, mana pool, poison counters, player-owned zones, commander reference (optional), has-drawn-this-turn, land-plays-remaining

**Abilities**
- `KeywordAbility` enum: ~50 keywords (Flying, Trample, Deathtouch, Lifelink, Haste, Vigilance, First Strike, Double Strike, Flash, Hexproof, Shroud, Menace, Reach, Ward, Indestructible, etc.)
- `ActivatedAbility`: cost + effect
- `TriggeredAbility`: trigger condition + effect
- `StaticAbility`: continuous effect descriptor
- `Effect` enum: composable effect primitives (Damage, Destroy, Exile, Draw, Discard, Counter, GainLife, LoseLife, Pump, CreateToken, Search, Shuffle, etc.)
- `TargetSpec`: targeting requirements (AnyTarget, Creature, Player, CreatureOrPlaneswalker, etc. with optional filters)

**Formats**
- `Format` enum: `{Standard, Modern, Pioneer, Legacy, Vintage, Commander, Pauper, ...}`
- Format rules: deck size, copy limits, starting life, banned/restricted lists
- Commander-specific: color identity, commander zone, command tax

### Design Principle: Enums Over Strings

All categorical values use Rust enums, never strings. This means:
- Typos are compile errors
- Pattern matching is exhaustive (compiler warns on unhandled variants)
- Serialization/deserialization is derived automatically via serde

## Game Engine (`mtg-engine`)

### Core Design: Pure State Machine

```
GameState + Action → Result<GameState, GameError>
```

The engine is a pure function. Given a game state and a player action, it returns either a new game state or an error describing why the action is illegal. Properties:

- **Deterministic**: same state + same action = same result. RNG (shuffling) uses a seeded PRNG stored in the game state.
- **Immutable transitions**: the old state is preserved, the new state is returned. Enables undo, replay, branching (for AI evaluation).
- **Serializable**: full game state serializes to JSON via serde at any point. Enables golden tests, network sync, save/load.
- **Validating**: the engine rejects illegal actions with descriptive `GameError` values. It never panics on bad input.

### Actions

```rust
enum Action {
    PlayLand(GameObjectId),
    CastSpell(GameObjectId, Vec<Target>),
    ActivateAbility(GameObjectId, AbilityIndex, Vec<Target>),
    DeclareAttackers(Vec<(GameObjectId, AttackTarget)>),
    DeclareBlockers(Vec<(GameObjectId, GameObjectId)>),
    OrderBlockers(GameObjectId, Vec<GameObjectId>),
    PassPriority,
    PayMana(ManaCost),
    MakeChoice(Choice),
    Concede,
}
```

`AttackTarget` can be a player or a planeswalker (relevant for multiplayer — attackers choose which opponent/planeswalker to attack).

`Choice` represents a player decision the engine needs resolved:
- `ChooseTargets(Vec<Target>)` — targeting for spells/abilities
- `ChooseMode(Vec<usize>)` — modal spell mode selection
- `ChooseOrder(Vec<GameObjectId>)` — ordering (e.g., blocker damage order, triggered ability stack order)
- `ChooseCards(Vec<GameObjectId>)` — selecting cards (e.g., discard, sacrifice)
- `ChoosePlayer(PlayerId)` — selecting a player
- `ChooseYesNo(bool)` — binary decisions (e.g., "may" abilities, commander zone replacement)
- `ChooseNumber(u32)` — X costs, "choose a number" effects
- `ChooseColor(Color)` — "choose a color" effects

### Turn Structure

The turn is a state machine cycling through phases and steps:

1. **Beginning Phase**: Untap → Upkeep (priority) → Draw (priority)
2. **Pre-combat Main Phase** (priority, sorcery-speed allowed)
3. **Combat Phase**: Begin Combat (priority) → Declare Attackers (priority) → Declare Blockers (priority) → Combat Damage → End Combat (priority)
4. **Post-combat Main Phase** (priority, sorcery-speed allowed)
5. **Ending Phase**: End Step (priority) → Cleanup

The engine tracks: current phase/step, active player, priority holder, and what actions are legal in the current state.

### Priority System

Priority determines who can act and when:
- Active player gets priority first in each step/phase
- After a player acts (casts spell, activates ability), they retain priority
- When a player passes, the next player in turn order gets priority
- When all players pass in succession:
  - If the stack is empty → advance to next phase/step
  - If the stack has items → resolve the top item, then active player gets priority again

For multiplayer (up to 4 players), priority passes in turn order starting from the active player.

### The Stack

Last-in, first-out. Items on the stack:
- Spells being cast
- Activated abilities
- Triggered abilities

Resolution: top item resolves, checks for state-based actions, then active player gets priority. Triggered abilities that trigger during resolution are put on the stack before priority is given.

### Combat

1. **Declare Attackers**: active player chooses which creatures attack which opponents/planeswalkers. Creatures must be untapped and not have summoning sickness (unless they have haste). Taps attacking creatures (unless vigilance).
2. **Declare Blockers**: each defending player (in multiplayer, each attacked player independently) assigns blockers. Blocking restrictions (flying, menace, etc.) are enforced by the engine.
3. **Blocker ordering**: if a creature is blocked by multiple creatures, the attacker orders them (determines damage assignment order).
4. **Combat Damage**: simultaneous (except first strike / double strike). Trample excess goes to the player/planeswalker. Deathtouch makes 1 damage lethal for assignment purposes. Lifelink gains life equal to damage dealt.

### Continuous Effects & Layer System

The engine recalculates continuous effects from scratch on every state change using MTG's 7-layer system:

| Layer | Effect Type | Example |
|-------|------------|---------|
| 1 | Copy effects | Clone, Sakashima |
| 2 | Control-changing | Mind Control, Bribery |
| 3 | Text-changing | Glamerdye |
| 4 | Type-changing | Enchanted Evening, Blood Moon |
| 5 | Color-changing | Painter's Servant |
| 6 | Ability add/remove | Muraganda Petroglyphs |
| 7a | P/T from characteristic-defining abilities | Tarmogoyf |
| 7b | P/T setting | Humility |
| 7c | P/T modifications (effects) | Giant Growth, Glorious Anthem |
| 7d | P/T modifications from counters | +1/+1 counters |
| 7e | P/T switching | About Face |

Within each layer, effects are applied in timestamp order (the order they entered the battlefield). Dependency exceptions are handled per the comprehensive rules (rule 613.8).

Full recalculation is used instead of incremental updates. This is simpler to verify and Rust's speed makes it feasible even for complex board states.

### State-Based Actions

Checked whenever a player would receive priority:
- Creature with 0 or less toughness → graveyard
- Creature with lethal damage marked → graveyard (destroy)
- Player with 0 or less life → loses
- Player with 10+ poison counters → loses
- Aura not attached to legal permanent → graveyard
- Player forced to draw from empty library → loses
- Legendary rule: 2+ legendaries with same name under same control → owner chooses one, rest go to graveyard
- +1/+1 and -1/-1 counters cancel out
- Token not on the battlefield → ceases to exist

### Replacement Effects

Replacement effects modify events as they happen ("if X would happen, Y happens instead"). They are NOT triggered abilities — they don't use the stack and cannot be responded to.

Key replacement effects the engine must handle:
- **Damage prevention**: "Prevent all damage that would be dealt to..."
- **Damage redirection**: "If damage would be dealt to you, it is dealt to target creature instead"
- **Zone change replacement**: "If this would die, exile it instead" / "If this would be put into a graveyard from anywhere, shuffle it into its owner's library instead"
- **Commander replacement**: when a commander would go to graveyard or exile, owner may put it in the command zone instead
- **Enter-the-battlefield replacements**: "enters tapped" / "enters with N +1/+1 counters"
- **Draw replacement**: "If you would draw a card, instead..."

When multiple replacement effects apply to the same event, the affected object's controller (or the affected player) chooses which to apply first. The engine must prompt for this choice.

Replacement effects are tracked as part of continuous effects and recalculated via the layer system.

### Zone Transitions

When an object changes zones:
- It gets a new `GameObjectId` (it's a "new object")
- Replacement effects that modify zone changes apply (e.g., "if this would die, exile it instead")
- Triggered abilities that watch for zone changes trigger (e.g., "when a creature dies")
- Any effects/auras/equipment tracking the old ID lose their reference

## Card Ability System

### Hybrid Approach: Primitives + Lua

**~70% of cards**: keywords handled natively by the engine. Keywords modify engine behavior at specific checkpoints (combat, damage, targeting, etc.).

**~25% of cards**: effect primitives — composable `Effect` enum values that the engine executes. Covers damage, destruction, exile, card draw, life gain/loss, token creation, pumping, searching, countering, and similar common effects.

**~5% of cards**: Lua scripts via embedded `mlua` (Lua 5.4). Used for cards with unique mechanics that don't fit the primitive system. The Lua sandbox:
- Only has access to whitelisted engine functions
- Cannot directly mutate game state — it returns `Effect` values that the engine executes
- Every Lua script must have a corresponding test
- Scripts live in `scripts/cards/` with one file per card

### Keyword Implementation

Keywords hook into engine checkpoints:

- **Flying**: checked during blocker legality validation
- **Trample**: checked during combat damage assignment
- **Deathtouch**: modifies lethal damage threshold to 1
- **Lifelink**: triggers life gain during damage resolution
- **Haste**: bypasses summoning sickness check
- **Vigilance**: skips tap-on-attack
- **First Strike / Double Strike**: creates additional combat damage step
- **Flash**: allows casting at instant speed
- **Hexproof / Shroud**: checked during target legality validation
- **Menace**: requires 2+ blockers during blocker legality
- **Ward**: triggers when targeted, requires payment or counter
- **Indestructible**: replaces destroy effects with no-op

Keyword interactions (e.g., Deathtouch + Trample = 1 damage to each blocker, rest tramples) are handled by the engine natively.

### Effect Primitives

```rust
enum Effect {
    Damage { amount: DamageAmount, target: TargetRef },
    Destroy { target: TargetRef },
    Exile { target: TargetRef },
    ReturnToHand { target: TargetRef },
    DrawCards { player: PlayerRef, count: u32 },
    Discard { player: PlayerRef, count: u32 },
    GainLife { player: PlayerRef, amount: LifeAmount },
    LoseLife { player: PlayerRef, amount: LifeAmount },
    Pump { target: TargetRef, power: i32, toughness: i32, duration: Duration },
    CreateToken { controller: PlayerRef, token: TokenSpec, count: u32 },
    Counter { target: StackObjectRef },
    Search { player: PlayerRef, zone: Zone, filter: CardFilter, destination: Zone },
    Shuffle { player: PlayerRef },
    AddMana { player: PlayerRef, mana: ManaCost },
    PutCounters { target: TargetRef, counter_type: CounterType, count: u32 },
    Sequence(Vec<Effect>),
    Conditional { condition: Condition, then: Box<Effect>, otherwise: Option<Box<Effect>> },
    ForEach { selector: Selector, effect: Box<Effect> },
    Modal { modes: Vec<Effect>, choose: u32 },
}
```

`DamageAmount`, `LifeAmount` can be fixed values or dynamic (e.g., "equal to target's power"). `TargetRef` and `PlayerRef` resolve against the game state at resolution time.

## Commander / EDH Support

Specific rules for Commander format:
- **Color identity**: deck can only contain cards whose color identity is a subset of the commander's
- **Commander zone**: commander starts in the command zone, can be cast from there
- **Command tax**: commander costs {2} more for each previous cast from command zone
- **Commander damage**: 21 combat damage from a single commander = that player loses (tracked per commander per player)
- **100-card singleton**: deck validation enforces exactly 100 cards, no duplicates except basic lands
- **Starting life**: 40 (not 20)
- **Commander death replacement**: when a commander would go to graveyard or exile, owner may choose to put it in the command zone instead

## Multiplayer Support

The engine supports 2-4 players from the start:
- Turn order is clockwise (configurable)
- Priority passes in turn order from active player
- Combat: active player attacks one or more opponents independently; each defending player blocks their own attackers
- Targeting: "target opponent" can be any opponent, "each opponent" affects all
- Player elimination: when a player loses, their objects are exiled, spells on the stack are countered, and effects they own cease
- Last player standing wins

## CLI Test Harness (`mtg-cli`)

An interactive terminal application for playing test games:

- Display game state: each player's board, hand (for the active player), life totals, stack
- Prompt for actions: show legal actions, accept input
- Support 2-4 players (human hot-seat)
- Record mode: save all actions + game states to a JSON file (generates golden test fixtures)
- Replay mode: load a recorded game and step through it
- Uses hardcoded test cards initially (no card database dependency)

## Testing Strategy

### Layer 1: Unit Tests

Every public function in every crate has unit tests in `#[cfg(test)]` modules:
- `mtg-types`: serialization roundtrips, mana cost parsing, color identity calculation
- `mtg-engine`: individual rule checks per function

### Layer 2: Rule Scenario Tests

Located in `tests/scenarios/`, one file per MTG rule section mirroring `docs/rules/`:
- `test_trample_excess_damage_goes_to_player()`
- `test_first_strike_kills_before_regular_damage()`
- `test_deathtouch_plus_trample_assigns_one_to_each_blocker()`
- `test_legendary_rule_owner_chooses()`
- `test_commander_tax_increments()`
- Each test constructs a game state, applies actions, and asserts the expected outcome

### Layer 3: Golden File Tests

Located in `tests/golden/`:
- Full game transcripts as JSON: sequence of `(Action, ExpectedGameState)` pairs
- Generated by playing games through the CLI in record mode
- Any engine change that alters game outcomes fails these tests
- New golden files are committed with the code that creates the behavior they test

### Layer 4: Property-Based Tests

Using the `proptest` crate:
- Generate random valid game states and actions
- Assert invariants that must always hold:
  - Cards in all zones sum to original deck size (no duplication, no loss)
  - Life total is consistent with damage/gain/loss events
  - No object exists in two zones simultaneously
  - Game objects on battlefield have valid controllers
  - Priority is always held by exactly one player (or no one during non-priority steps)

## CI Pipeline

```bash
# .github/workflows/ci.yml runs on every push and PR:
cargo fmt --check              # Formatting (instant fail on violation)
cargo clippy -- -D warnings    # Lint (zero-warnings policy)
cargo test                     # Unit + scenario + golden tests
cargo test --features fuzz     # Property-based tests
cargo deny check               # Dependency audit (license + vulnerability)
./scripts/check-docs.sh        # Verify docs/rules/ coverage matches engine
```

Zero-warnings clippy policy prevents sloppy Rust: dead code, unused imports, non-idiomatic patterns are all compile-time failures.

## CLAUDE.md Contract

The `CLAUDE.md` at repo root will encode these rules for AI agents:

### Architecture Rules
- Respect dependency layering — `mtg-types` has zero internal deps
- `mtg-engine` and `mtg-cards` cannot depend on each other
- No `unwrap()` in library code — use `Result` and `?` operator
- No `unsafe` blocks without explicit justification
- Prefer enums over strings for all categorical values
- All public types derive `Debug, Clone, Serialize, Deserialize`

### Testing Mandate
- Every new rule implementation must include a scenario test
- Every scenario test must reference the specific MTG comprehensive rule number
- Every new keyword must have interaction tests with existing keywords
- Every Lua card script must have a corresponding test
- Update `docs/rules/` when adding new engine behavior

### Commit Discipline
- Each commit must pass `./scripts/check.sh`
- Commit messages reference the rule or feature being implemented
- Never commit broken tests

### Code Style
- Functions that modify game state return `Result<GameState, GameError>`
- Use descriptive error variants in `GameError` enum
- Keep functions under 50 lines — extract helpers for complex logic
- Comments explain "why", not "what"

## External Dependencies (Rust Crates)

| Crate | Purpose | Layer |
|-------|---------|-------|
| `serde` + `serde_json` | Serialization for all types | types, engine |
| `mlua` | Lua 5.4 scripting sandbox (actively maintained) | engine |
| `proptest` | Property-based testing | dev-dependency |
| `thiserror` | Error type derivation | engine |
| `rand` + `rand_chacha` | Seeded PRNG for shuffling | engine |
| `clap` | CLI argument parsing | cli |
| `colored` | Terminal output formatting | cli |

Minimal dependency footprint. `cargo-deny` audits all transitive dependencies for known vulnerabilities and license compliance.

## What This Sub-project Does NOT Include

- Card database ingestion (sub-project 2)
- Networking / WebSocket server (sub-project 3)
- AI / LLM integration (sub-project 4)
- Deck builder UI (sub-project 5)
- Game board UI (sub-project 6)
- Scryfall image fetching
- User authentication
- Persistence / database

## Success Criteria

Sub-project 1 is complete when:

1. Two hardcoded test decks can play a full game through the CLI
2. All MTG turn phases and steps execute correctly
3. The priority system handles multiplayer (2-4 players)
4. Combat with at least 10 keyword abilities works correctly (including interactions like deathtouch + trample)
5. The layer system correctly resolves continuous effects
6. At least 3 golden file tests pass (full game replays)
7. Property-based tests verify core invariants
8. CI pipeline is green with zero clippy warnings
9. `CLAUDE.md` and `docs/rules/` are comprehensive enough for an agent to implement new keywords without additional guidance
