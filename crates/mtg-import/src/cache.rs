use mtg_types::card::Card;
use mtg_types::metadata::CardMetadata;
use std::path::Path;

/// Data stored in the binary cache.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct CacheData {
    pub cards: Vec<Card>,
    pub metadata: Vec<CardMetadata>,
}

pub fn write_cache(
    path: &Path,
    cards: &[Card],
    metadata: &[CardMetadata],
) -> Result<(), Box<dyn std::error::Error>> {
    let data = CacheData {
        cards: cards.to_vec(),
        metadata: metadata.to_vec(),
    };
    let encoded = bincode::serialize(&data)?;
    std::fs::write(path, encoded)?;
    Ok(())
}

#[allow(dead_code)]
pub fn read_cache(path: &Path) -> Result<CacheData, Box<dyn std::error::Error>> {
    let bytes = std::fs::read(path)?;
    let data: CacheData = bincode::deserialize(&bytes)?;
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mtg_types::card::{CardId, CardType};
    use mtg_types::color::ColorSet;
    use mtg_types::mana::ManaCost;
    use mtg_types::metadata::Rarity;

    #[test]
    fn test_cache_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let cache_path = dir.path().join("test.bin");

        let cards = vec![Card {
            id: CardId(999),
            name: "Cache Test".to_string(),
            mana_cost: ManaCost::parse("{R}").unwrap(),
            supertypes: vec![],
            card_types: vec![CardType::Instant],
            subtypes: vec![],
            oracle_text: "Deal 3 damage.".to_string(),
            power: None,
            toughness: None,
            loyalty: None,
            color_identity: ColorSet::new(),
            keywords: vec![],
            abilities: vec![],
        }];
        let metadata = vec![CardMetadata {
            card_id: CardId(999),
            set_code: "TST".to_string(),
            set_name: "Test".to_string(),
            rarity: Rarity::Uncommon,
            collector_number: "42".to_string(),
            artist: "Artist".to_string(),
            flavor_text: Some("Boom.".to_string()),
            image_uri: None,
            legalities: std::collections::HashMap::new(),
        }];

        write_cache(&cache_path, &cards, &metadata).unwrap();
        let loaded = read_cache(&cache_path).unwrap();

        assert_eq!(loaded.cards.len(), 1);
        assert_eq!(loaded.cards[0].name, "Cache Test");
        assert_eq!(loaded.metadata.len(), 1);
        assert_eq!(loaded.metadata[0].set_code, "TST");
    }
}
