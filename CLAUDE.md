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

The engine is a pure state machine: `GameState + Action → Result<GameState, GameError>`
- **Deterministic**: same state + same action = same result (seeded PRNG)
- **Immutable transitions**: old state preserved, new state returned
- **Serializable**: full game state serializes to JSON via serde
- **Validating**: rejects illegal actions with descriptive `GameError`, never panics

## Testing Mandate

- Every new rule implementation MUST include a scenario test in `tests/scenarios/`
- Every scenario test MUST reference the specific MTG comprehensive rule number in a comment
- Every new keyword MUST have interaction tests with existing keywords
- Every Lua card script MUST have a corresponding test
- Update `docs/rules/` when adding new engine behavior
- Property-based tests in `tests/property/` verify core invariants

## Commit Discipline

- Each commit must pass `./scripts/check.sh`
- Commit messages reference the rule or feature being implemented
- Never commit broken tests

## Running

```bash
./scripts/check.sh           # Full local CI check
cargo test --all              # Run all tests
cargo test --test turn_structure  # Run specific scenario tests
cargo test --all -- --nocapture   # Run with output
cargo clippy --all-targets --all-features -- -D warnings  # Clippy
```
