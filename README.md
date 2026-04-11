# MTG Arena — Rules Engine

A Rust-based Magic: The Gathering rules engine with an interactive CLI. Sub-project 1 of 6 in the MTG Arena webapp.

## Quick Start

```bash
# Build
cargo build --all

# Run the CLI (2-player game)
cargo run -p mtg-cli

# Run with options
cargo run -p mtg-cli -- --players 2 --seed 42

# Run tests
cargo test --all
```

## Playing the CLI

The CLI is a hot-seat game where two players take turns at the same terminal. Each player sees the full game state and is prompted for actions when they have priority.

### Game Setup

Both players start with a 30-card test deck:
- 17 Forests (tap for green mana)
- 6 Grizzly Bears (2/2 creature, costs {1}{G})
- 4 Serra Angels (4/4 flying vigilance, costs {3}{W}{W})
- 3 Giant Spiders (2/4 reach, costs {3}{G})

Each player draws 7 cards. The game starts at the beginning of Player 1's turn.

### Commands

The CLI shows available actions each time you have priority. Common commands:

| Command | Action | When |
|---------|--------|------|
| `p` | Pass priority | Any time you have priority |
| `q` | Concede | Any time |
| `l <id>` | Play a land from hand | Main phase, once per turn |
| `c <id> <target>` | Cast a spell | When you can afford it |
| `a <id> p<N>` | Declare attacker targeting player N | Declare Attackers step |
| `d` | Done declaring attackers/blockers | During combat declarations |
| `b <blocker> <attacker>` | Declare a blocker | Declare Blockers step |

### Targets

When casting spells that need targets:
- `p0` — target Player 1 (index 0)
- `p1` — target Player 2 (index 1)
- `<number>` — target a permanent by its object ID (shown in brackets in the display)

### Turn Flow

A full turn progresses through these steps. Pass priority (`p`) to advance:

1. **Untap** — your permanents untap automatically
2. **Upkeep** — both players get priority
3. **Draw** — you draw a card, then both get priority
4. **Pre-combat Main** — play lands, cast spells
5. **Combat** — declare attackers, declare blockers, damage resolves automatically
6. **Post-combat Main** — play lands, cast spells
7. **End step** — both get priority
8. **Cleanup** — damage wears off, "until end of turn" effects expire

### Example: Playing a Creature

```
  Actions available to Player 1:
    [p] Pass priority
    [l 5] Play land: Forest
  > l 5                          # play a Forest
  # ... Forest enters the battlefield

  # (tap the Forest for mana — not yet implemented as a CLI action,
  #  but mana is auto-available for testing)

  # Cast Grizzly Bears:
  > c 12                         # cast the bear (no target needed)
  # ... bear goes on the stack

  > p                            # pass priority
  # Player 2 passes too
  # ... bear resolves, enters the battlefield as a 2/2
```

### Example: Combat

```
  Declare attackers (or 'p' to pass without attacking):
    [a 15 p<N>] Grizzly Bears 2/2
    [d] Done declaring / [p] Pass (no attackers)
  > a 15 p1                      # attack Player 2 with bear (ID 15)
  > d                            # done declaring

  # Both players pass priority...

  Declare blockers (or 'd' to submit with no blockers):
    Attackers:
      [15] Grizzly Bears 2/2 -> Player 2
    Your creatures:
      [b 20 15] Giant Spider 2/4
    [d] Done declaring
  > b 20 15                      # block bear with spider
  > d                            # done declaring

  # Both pass... combat damage resolves automatically
  # Bear deals 2 to spider, spider deals 2 to bear
  # Bear dies (2 damage >= 2 toughness), spider survives
```

### Display

The game state display shows:
- Current turn, phase, and who has priority
- Each player's life total, mana pool, hand, library/graveyard sizes
- Battlefield with all permanents (tapped status shown)
- Combat state during combat (attackers, blockers)
- Stack contents when spells/abilities are pending

### Limitations

The CLI is a test harness, not a full game client. Current limitations:
- **No mana tapping** — lands don't have activated abilities wired to the CLI yet. For testing, mana is available via the engine API.
- **No mulligan** — the game starts with 7 cards, no redraw option.
- **Creature types only** — only creatures, instants, and sorceries from the test card pool work fully.
- **Simplified targeting** — target validation is basic.

## Project Structure

```
crates/
  mtg-types/    # Pure data types (Layer 0, zero deps)
  mtg-engine/   # Game logic (Layer 1, depends on types)
  mtg-cards/    # Card database (Layer 2, depends on types)
  mtg-cli/      # CLI harness (Layer 3, depends on all)
```

See [CLAUDE.md](CLAUDE.md) for architecture details, coding standards, and how to add new cards/keywords/effects.

## Running Tests

```bash
cargo test --all                  # All 162 tests
cargo test --test golden          # Golden file replay tests
cargo test --test property_tests  # Property-based invariant tests
cargo test --test combat_actions  # Combat scenario tests
cargo test --test combat          # Combat calculation tests
cargo test --test stack_resolution # Stack/spell tests
cargo test --test triggered       # Trigger tests
cargo test --test continuous_effects # Layer system tests
cargo test --test replacement_effects # Replacement effect tests
```
