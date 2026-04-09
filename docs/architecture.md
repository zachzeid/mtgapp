# Architecture

## Dependency Graph

```
mtg-cli (Layer 3)
  ↓ depends on
mtg-engine (Layer 1)    mtg-cards (Layer 2)
  ↓ both depend on ↓
mtg-types (Layer 0)
```

## Design Principles

### Pure State Machine
The engine core is a pure function:
```
GameState + Action → Result<GameState, GameError>
```

Properties:
- **Deterministic**: seeded PRNG, same inputs = same outputs
- **Immutable transitions**: old state preserved, new state returned
- **Serializable**: full state serializes to JSON at any point
- **Validating**: illegal actions return descriptive errors, never panics

### Dependency Layering
Enforced by Cargo.toml — cannot be violated without a compile error.

### Enums Over Strings
All categorical values use Rust enums for compile-time safety.

## Crate Overview

| Crate | Purpose | Key Types |
|-------|---------|-----------|
| `mtg-types` | Data types | Color, ManaCost, Card, GameObject, Action, Effect |
| `mtg-engine` | Game logic | GameState, apply_action(), combat, priority, SBAs |
| `mtg-cards` | Card database | CardDatabase, with_test_cards() |
| `mtg-cli` | CLI harness | Interactive game runner |
