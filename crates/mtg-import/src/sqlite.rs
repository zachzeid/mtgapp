use mtg_types::card::Card;
use mtg_types::metadata::CardMetadata;
use rusqlite::{params, Connection};
use std::path::Path;

pub fn write_to_sqlite(
    path: &Path,
    cards: &[Card],
    metadata: &[CardMetadata],
) -> Result<(), Box<dyn std::error::Error>> {
    // Delete existing db if present
    if path.exists() {
        std::fs::remove_file(path)?;
    }

    let conn = Connection::open(path)?;

    // Create tables
    conn.execute_batch(
        "CREATE TABLE cards (
            id INTEGER PRIMARY KEY,
            name TEXT UNIQUE NOT NULL,
            mana_cost TEXT,
            card_types TEXT NOT NULL,
            supertypes TEXT,
            subtypes TEXT,
            oracle_text TEXT,
            power INTEGER,
            toughness INTEGER,
            loyalty INTEGER,
            color_identity TEXT,
            keywords TEXT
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
            legalities TEXT
        );

        CREATE INDEX idx_cards_name ON cards(name);
        CREATE INDEX idx_metadata_card ON card_metadata(card_id);
        CREATE INDEX idx_metadata_set ON card_metadata(set_code);",
    )?;

    // Insert cards
    let mut stmt = conn.prepare(
        "INSERT OR IGNORE INTO cards (id, name, mana_cost, card_types, supertypes, subtypes, oracle_text, power, toughness, loyalty, color_identity, keywords)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
    )?;

    for card in cards {
        let card_types_json = serde_json::to_string(&card.card_types)?;
        let supertypes_json = serde_json::to_string(&card.supertypes)?;
        let subtypes_json = serde_json::to_string(&card.subtypes)?;
        let color_json = serde_json::to_string(&card.color_identity)?;
        let keywords_json = serde_json::to_string(&card.keywords)?;
        let mana_cost_str = if card.mana_cost.symbols.is_empty() {
            None
        } else {
            Some(serde_json::to_string(&card.mana_cost)?)
        };

        stmt.execute(params![
            card.id.0 as i64,
            card.name,
            mana_cost_str,
            card_types_json,
            supertypes_json,
            subtypes_json,
            card.oracle_text,
            card.power,
            card.toughness,
            card.loyalty,
            color_json,
            keywords_json,
        ])?;
    }

    // Insert metadata
    let mut meta_stmt = conn.prepare(
        "INSERT INTO card_metadata (card_id, set_code, set_name, rarity, collector_number, artist, flavor_text, image_uri, legalities)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
    )?;

    for meta in metadata {
        let rarity_str = format!("{:?}", meta.rarity);
        let legalities_json = serde_json::to_string(&meta.legalities)?;

        meta_stmt.execute(params![
            meta.card_id.0 as i64,
            meta.set_code,
            meta.set_name,
            rarity_str,
            meta.collector_number,
            meta.artist,
            meta.flavor_text,
            meta.image_uri,
            legalities_json,
        ])?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use mtg_types::card::{CardId, CardType};
    use mtg_types::color::ColorSet;
    use mtg_types::mana::ManaCost;
    use mtg_types::metadata::Rarity;

    fn test_card() -> Card {
        Card {
            id: CardId(12345),
            name: "Test Card".to_string(),
            mana_cost: ManaCost::parse("{1}{G}").unwrap(),
            supertypes: vec![],
            card_types: vec![CardType::Creature],
            subtypes: vec!["Bear".to_string()],
            oracle_text: "Test oracle text".to_string(),
            power: Some(2),
            toughness: Some(2),
            loyalty: None,
            color_identity: ColorSet::new(),
            keywords: vec![],
            abilities: vec![],
        }
    }

    fn test_metadata() -> CardMetadata {
        CardMetadata {
            card_id: CardId(12345),
            set_code: "TST".to_string(),
            set_name: "Test Set".to_string(),
            rarity: Rarity::Common,
            collector_number: "1".to_string(),
            artist: "Test Artist".to_string(),
            flavor_text: None,
            image_uri: None,
            legalities: std::collections::HashMap::new(),
        }
    }

    #[test]
    fn test_write_and_read_sqlite() {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("test.db");

        let cards = vec![test_card()];
        let metadata = vec![test_metadata()];

        write_to_sqlite(&db_path, &cards, &metadata).unwrap();

        // Verify by reading back
        let conn = Connection::open(&db_path).unwrap();
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM cards", [], |row| row.get(0))
            .unwrap();
        assert_eq!(count, 1);

        let name: String = conn
            .query_row(
                "SELECT name FROM cards WHERE id = ?1",
                params![12345i64],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(name, "Test Card");

        let meta_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM card_metadata", [], |row| row.get(0))
            .unwrap();
        assert_eq!(meta_count, 1);
    }
}
