# Card Database — MTGJSON Ingestion & Storage Design Spec

**Date:** 2026-04-11
**Status:** Draft
**Scope:** Parse AllPrintings.json into Card + CardMetadata, store in SQLite (source of truth) and binary cache (fast loading). Standalone import binary + shell script. REST API deferred to a later spec.
**Depends on:** Sub-project 1 (mtg-types Card type)

## Overview

Replace hardcoded test cards with real MTG card data from MTGJSON. A standalone `mtg-import` binary parses AllPrintings.json (~130MB), writes to SQLite (canonical store for future API use), and generates a bincode binary cache for fast engine loading. The `mtg-cards` crate gains a `CardStore` that loads from the binary cache into memory.

## Data Flow

```
MTGJSON (download)
       ↓
AllPrintings.json (~130MB)
       ↓
mtg-import binary (parse + map)
       ↓
┌──────────────────┐    ┌──────────────────┐
│ data/cards.db    │    │ data/cards.bin   │
│ (SQLite, ~20MB)  │    │ (bincode, ~15MB) │
│ source of truth  │    │ fast-load cache  │
│ for future API   │    │ for engine       │
└──────────────────┘    └──────────────────┘
                               ↓
                    mtg-cards::CardStore
                    (in-memory, loaded at startup)
```

## New Types

### CardMetadata (in mtg-types)

```rust
pub struct CardMetadata {
    pub card_id: CardId,
    pub set_code: String,
    pub set_name: String,
    pub rarity: Rarity,
    pub collector_number: String,
    pub artist: String,
    pub flavor_text: Option<String>,
    pub image_uri: Option<String>,  // Scryfall image URL
    pub legalities: HashMap<Format, Legality>,
}

pub enum Rarity {
    Common,
    Uncommon,
    Rare,
    Mythic,
    Special,
}

pub enum Legality {
    Legal,
    Banned,
    Restricted,
    NotLegal,
}
```

`CardMetadata` is stored alongside `Card` but is NOT used by the engine — it's for the deck builder UI and API.

## MTGJSON Field Mapping

AllPrintings.json is organized as `{ "data": { "SET_CODE": { "cards": [...] } } }`. Each card object maps as follows:

| MTGJSON field | Our type | Notes |
|--------------|----------|-------|
| `name` | `Card.name` | Direct |
| `manaCost` | `Card.mana_cost` | Parse `{2}{U}{G}` notation via `ManaCost::parse()` |
| `supertypes` | `Card.supertypes` | Map strings to `Supertype` enum, skip unknown |
| `types` | `Card.card_types` | Map strings to `CardType` enum, skip unknown |
| `subtypes` | `Card.subtypes` | Keep as `Vec<String>` |
| `power` | `Card.power` | Parse to `Option<i32>`, handle `*` as None |
| `toughness` | `Card.toughness` | Same |
| `loyalty` | `Card.loyalty` | Parse to `Option<i32>` |
| `colorIdentity` | `Card.color_identity` | Map `["W","U"]` to `ColorSet` |
| `keywords` | `Card.keywords` | Map to `KeywordAbility` enum, skip unrecognized |
| `text` | `Card.oracle_text` | Store as-is, not parsed into abilities |
| `setCode` | `CardMetadata.set_code` | |
| `rarity` | `CardMetadata.rarity` | Map to `Rarity` enum |
| `artist` | `CardMetadata.artist` | |
| `flavorText` | `CardMetadata.flavor_text` | |
| `number` | `CardMetadata.collector_number` | |
| `legalities` | `CardMetadata.legalities` | Map format names to `Legality` |

### Card ID Assignment

MTGJSON cards don't have numeric IDs matching our `CardId(u64)`. Strategy: hash the card name to produce a stable `CardId`. Cards with the same name across sets share the same `CardId` — they're the same game object (different printings). The `CardMetadata` tracks per-printing info.

For deduplication: AllPrintings has the same card in many sets. We keep ONE `Card` per unique name (the most recent printing's data) and multiple `CardMetadata` entries (one per printing).

### Abilities

`Card.abilities` is set to `vec![]` for imported cards. Oracle text is stored in `oracle_text` but NOT parsed into `AbilityDef` structures — that's an NLP problem deferred to the AI agent. Keywords ARE mapped to `Card.keywords` since MTGJSON provides them structured.

This means imported cards with keywords (flying, trample, etc.) work correctly in combat, but cards with complex abilities (activated, triggered, static) won't have engine-executable effects. They'll need manual `AbilityDef` entries or Lua scripts for full functionality.

## New Crate: mtg-import

Standalone binary for importing card data.

```
crates/mtg-import/
├── Cargo.toml       # deps: mtg-types, serde, serde_json, rusqlite, bincode
└── src/
    ├── main.rs      # CLI: parse args, run import
    ├── parser.rs    # Parse AllPrintings.json into Card + CardMetadata
    ├── sqlite.rs    # Write to SQLite database
    └── cache.rs     # Write binary cache via bincode
```

**Dependencies:** serde_json (JSON parsing), rusqlite (SQLite), bincode (binary serialization)

**Usage:**
```bash
cargo run -p mtg-import -- --source data/AllPrintings.json --db data/cards.db --cache data/cards.bin
```

**What it does:**
1. Opens AllPrintings.json, streams through sets and cards
2. For each card: map fields to `Card` + `CardMetadata`, deduplicate by name
3. Write all cards to SQLite with schema: `cards` table + `card_metadata` table
4. Serialize `Vec<Card>` to bincode binary file

## Changes to mtg-cards

The existing `mtg-cards` crate evolves:

```
crates/mtg-cards/src/
├── lib.rs
├── db.rs           # Existing — CardDatabase::with_test_cards() stays for tests
├── store.rs        # NEW — CardStore: loads from binary cache, lookup by name/id/filter
├── parser.rs       # Existing stub — remains a stub (parsing moves to mtg-import)
└── sqlite.rs       # NEW — SqliteCardStore: reads from SQLite (for future API)
```

### CardStore

```rust
pub struct CardStore {
    cards: HashMap<CardId, Card>,
    metadata: HashMap<CardId, Vec<CardMetadata>>,  // multiple printings per card
    by_name: HashMap<String, CardId>,
}

impl CardStore {
    pub fn load_from_cache(path: &Path) -> Result<Self, Error>;
    pub fn get(&self, id: CardId) -> Option<&Card>;
    pub fn find_by_name(&self, name: &str) -> Option<&Card>;
    pub fn search(&self, query: &CardQuery) -> Vec<&Card>;
    pub fn into_registry(self) -> HashMap<CardId, Card>;
    pub fn all_cards(&self) -> &HashMap<CardId, Card>;
}
```

`CardStore::into_registry()` produces the `HashMap<CardId, Card>` that `new_game()` expects, making it a drop-in replacement for `CardDatabase::into_registry()`.

### CardQuery (simple search)

```rust
pub struct CardQuery {
    pub name_contains: Option<String>,
    pub card_type: Option<CardType>,
    pub color: Option<Color>,
    pub format: Option<Format>,
    pub max_cmc: Option<u32>,
}
```

## SQLite Schema

```sql
CREATE TABLE cards (
    id INTEGER PRIMARY KEY,
    name TEXT UNIQUE NOT NULL,
    mana_cost TEXT,
    card_types TEXT NOT NULL,     -- JSON array
    supertypes TEXT,              -- JSON array
    subtypes TEXT,                -- JSON array
    oracle_text TEXT,
    power INTEGER,
    toughness INTEGER,
    loyalty INTEGER,
    color_identity TEXT,          -- JSON array of color chars
    keywords TEXT                 -- JSON array
);

CREATE TABLE card_metadata (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    card_id INTEGER NOT NULL REFERENCES cards(id),
    set_code TEXT NOT NULL,
    set_name TEXT NOT NULL,
    rarity TEXT NOT NULL,
    collector_number TEXT,
    artist TEXT,
    flavor_text TEXT,
    image_uri TEXT,
    legalities TEXT               -- JSON object
);

CREATE INDEX idx_cards_name ON cards(name);
CREATE INDEX idx_metadata_card ON card_metadata(card_id);
CREATE INDEX idx_metadata_set ON card_metadata(set_code);
```

## Shell Script: scripts/import-cards.sh

```bash
#!/usr/bin/env bash
set -euo pipefail

DATA_DIR="data"
mkdir -p "$DATA_DIR"

# Download AllPrintings.json if not present
if [ ! -f "$DATA_DIR/AllPrintings.json" ]; then
    echo "Downloading AllPrintings.json from MTGJSON..."
    curl -L -o "$DATA_DIR/AllPrintings.json.zip" \
        "https://mtgjson.com/api/v5/AllPrintings.json.zip"
    unzip -o "$DATA_DIR/AllPrintings.json.zip" -d "$DATA_DIR"
    rm "$DATA_DIR/AllPrintings.json.zip"
fi

echo "Importing cards..."
cargo run --release -p mtg-import -- \
    --source "$DATA_DIR/AllPrintings.json" \
    --db "$DATA_DIR/cards.db" \
    --cache "$DATA_DIR/cards.bin"

echo "Import complete."
```

## Workspace Changes

Add `mtg-import` to the workspace `Cargo.toml`:
```toml
members = [
    "crates/mtg-types",
    "crates/mtg-engine",
    "crates/mtg-cards",
    "crates/mtg-cli",
    "crates/mtg-import",
]
```

Add new workspace dependencies:
```toml
rusqlite = { version = "0.32", features = ["bundled"] }
bincode = "1"
```

Add `data/` to `.gitignore` (AllPrintings.json and generated files shouldn't be committed).

## File Changes

### New crate
- `crates/mtg-import/` — standalone import binary with parser, SQLite writer, cache generator

### New files
- `crates/mtg-types/src/metadata.rs` — `CardMetadata`, `Rarity`, `Legality`
- `crates/mtg-cards/src/store.rs` — `CardStore`, `CardQuery`

### Modified files
- `Cargo.toml` — add mtg-import to workspace, add rusqlite + bincode deps
- `crates/mtg-types/src/lib.rs` — add metadata module
- `crates/mtg-cards/Cargo.toml` — add bincode dependency
- `crates/mtg-cards/src/lib.rs` — add store module
- `scripts/import-cards.sh` — replace stub with real script
- `.gitignore` — add `data/`

### Unchanged
- `crates/mtg-engine/` — no changes (consumes `HashMap<CardId, Card>` as before)
- `crates/mtg-cli/` — no changes (could optionally use CardStore instead of test cards)
- `crates/mtg-cards/src/db.rs` — stays as-is for test cards

## Test Strategy

- **Parser unit tests**: parse a small hand-crafted JSON snippet matching MTGJSON format, verify Card fields are correctly mapped
- **Field mapping tests**: verify ManaCost parsing, keyword mapping, color identity, type mapping for edge cases (split cards, `*/*` power/toughness, cards with no mana cost)
- **Roundtrip test**: parse → write to SQLite → read from SQLite → verify matches
- **Cache test**: parse → write to bincode → load from bincode → verify matches
- **CardStore test**: load from cache, search by name, search by type/color

No integration test against real AllPrintings.json in CI (too large). Tests use small fixture JSON.

## Success Criteria

1. `mtg-import` parses AllPrintings.json and produces cards.db + cards.bin
2. CardStore loads from cards.bin in under 1 second
3. CardStore.find_by_name("Lightning Bolt") returns the correct card
4. Keywords from MTGJSON correctly map to KeywordAbility enum
5. ManaCost parsing handles all MTGJSON notation ({X}, {2/W}, {W/U}, etc.)
6. CardMetadata stores per-printing info (set, rarity, artist, image)
7. SQLite database has correct schema and can be queried
8. scripts/import-cards.sh downloads and imports successfully
9. All existing engine tests continue to pass (CardDatabase::with_test_cards unchanged)
