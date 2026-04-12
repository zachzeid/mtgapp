use std::collections::HashMap;
use std::path::Path;

use mtg_types::card::{Card, CardId, CardType};
use mtg_types::color::Color;
use mtg_types::format::Format;
use mtg_types::metadata::{CardMetadata, Legality};

/// Binary cache format — must match mtg-import's CacheData.
#[derive(serde::Deserialize)]
struct CacheData {
    cards: Vec<Card>,
    metadata: Vec<CardMetadata>,
}

/// Simple card search query.
pub struct CardQuery {
    pub name_contains: Option<String>,
    pub card_type: Option<CardType>,
    pub color: Option<Color>,
    pub format: Option<Format>,
    pub max_cmc: Option<u32>,
}

impl CardQuery {
    pub fn new() -> Self {
        Self {
            name_contains: None,
            card_type: None,
            color: None,
            format: None,
            max_cmc: None,
        }
    }
}

impl Default for CardQuery {
    fn default() -> Self {
        Self::new()
    }
}

/// In-memory card store loaded from the binary cache.
/// Provides fast lookup by ID, name, and filtered search.
pub struct CardStore {
    cards: HashMap<CardId, Card>,
    metadata: HashMap<CardId, Vec<CardMetadata>>,
    by_name: HashMap<String, CardId>,
}

impl CardStore {
    /// Load from a bincode binary cache file.
    pub fn load_from_cache(path: &Path) -> Result<Self, Box<dyn std::error::Error>> {
        let bytes = std::fs::read(path)?;
        let data: CacheData = bincode::deserialize(&bytes)?;

        let mut cards = HashMap::new();
        let mut by_name = HashMap::new();
        for card in data.cards {
            by_name.insert(card.name.clone().to_lowercase(), card.id);
            cards.insert(card.id, card);
        }

        let mut metadata: HashMap<CardId, Vec<CardMetadata>> = HashMap::new();
        for meta in data.metadata {
            metadata.entry(meta.card_id).or_default().push(meta);
        }

        Ok(Self {
            cards,
            metadata,
            by_name,
        })
    }

    /// Get a card by ID.
    pub fn get(&self, id: CardId) -> Option<&Card> {
        self.cards.get(&id)
    }

    /// Find a card by exact name (case-insensitive).
    pub fn find_by_name(&self, name: &str) -> Option<&Card> {
        let id = self.by_name.get(&name.to_lowercase())?;
        self.cards.get(id)
    }

    /// Get metadata for a card (all printings).
    pub fn get_metadata(&self, id: CardId) -> Option<&Vec<CardMetadata>> {
        self.metadata.get(&id)
    }

    /// Search for cards matching a query.
    pub fn search(&self, query: &CardQuery) -> Vec<&Card> {
        self.cards
            .values()
            .filter(|card| {
                if let Some(ref name) = query.name_contains {
                    if !card.name.to_lowercase().contains(&name.to_lowercase()) {
                        return false;
                    }
                }
                if let Some(ref ct) = query.card_type {
                    if !card.card_types.contains(ct) {
                        return false;
                    }
                }
                if let Some(ref color) = query.color {
                    if !card.color_identity.contains(*color) {
                        return false;
                    }
                }
                if let Some(ref format) = query.format {
                    // Check if the card is legal in this format via metadata
                    let legal = self
                        .metadata
                        .get(&card.id)
                        .and_then(|metas| metas.first())
                        .map(|meta| {
                            meta.legalities.get(format).is_some_and(|l| {
                                *l == Legality::Legal || *l == Legality::Restricted
                            })
                        })
                        .unwrap_or(false);
                    if !legal {
                        return false;
                    }
                }
                if let Some(max) = query.max_cmc {
                    if card.mana_cost.cmc() > max {
                        return false;
                    }
                }
                true
            })
            .collect()
    }

    /// Get the total number of unique cards.
    pub fn len(&self) -> usize {
        self.cards.len()
    }

    /// Check if the store is empty.
    pub fn is_empty(&self) -> bool {
        self.cards.is_empty()
    }

    /// Convert into a HashMap<CardId, Card> for the engine's new_game().
    pub fn into_registry(self) -> HashMap<CardId, Card> {
        self.cards
    }

    /// Get a reference to all cards.
    pub fn all_cards(&self) -> &HashMap<CardId, Card> {
        &self.cards
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mtg_types::card::{Card, CardId, CardType};
    use mtg_types::color::{Color, ColorSet};
    use mtg_types::mana::ManaCost;
    use mtg_types::metadata::{CardMetadata, Rarity};

    fn write_test_cache(path: &Path) {
        let cards = vec![
            Card {
                id: CardId(1),
                name: "Lightning Bolt".to_string(),
                mana_cost: ManaCost::parse("{R}").unwrap(),
                supertypes: vec![],
                card_types: vec![CardType::Instant],
                subtypes: vec![],
                oracle_text: "Deal 3 damage.".to_string(),
                power: None,
                toughness: None,
                loyalty: None,
                color_identity: ColorSet::from_colors(&[Color::Red]),
                keywords: vec![],
                abilities: vec![],
            },
            Card {
                id: CardId(2),
                name: "Grizzly Bears".to_string(),
                mana_cost: ManaCost::parse("{1}{G}").unwrap(),
                supertypes: vec![],
                card_types: vec![CardType::Creature],
                subtypes: vec!["Bear".to_string()],
                oracle_text: String::new(),
                power: Some(2),
                toughness: Some(2),
                loyalty: None,
                color_identity: ColorSet::from_colors(&[Color::Green]),
                keywords: vec![],
                abilities: vec![],
            },
        ];
        let metadata = vec![CardMetadata {
            card_id: CardId(1),
            set_code: "A25".to_string(),
            set_name: "Masters 25".to_string(),
            rarity: Rarity::Uncommon,
            collector_number: "141".to_string(),
            artist: "Christopher Moeller".to_string(),
            flavor_text: None,
            image_uri: None,
            legalities: std::collections::HashMap::new(),
        }];

        // Serialize matching CacheData format
        #[derive(serde::Serialize)]
        struct CacheDataWrite {
            cards: Vec<Card>,
            metadata: Vec<CardMetadata>,
        }

        let data = CacheDataWrite { cards, metadata };
        let encoded = bincode::serialize(&data).unwrap();
        std::fs::write(path, encoded).unwrap();
    }

    #[test]
    fn test_load_from_cache() {
        let dir = tempfile::tempdir().unwrap();
        let cache_path = dir.path().join("test.bin");
        write_test_cache(&cache_path);

        let store = CardStore::load_from_cache(&cache_path).unwrap();
        assert_eq!(store.len(), 2);
    }

    #[test]
    fn test_find_by_name() {
        let dir = tempfile::tempdir().unwrap();
        let cache_path = dir.path().join("test.bin");
        write_test_cache(&cache_path);

        let store = CardStore::load_from_cache(&cache_path).unwrap();
        let bolt = store.find_by_name("Lightning Bolt").unwrap();
        assert_eq!(bolt.mana_cost.cmc(), 1);

        // Case insensitive
        let bolt2 = store.find_by_name("lightning bolt").unwrap();
        assert_eq!(bolt2.id, bolt.id);

        assert!(store.find_by_name("Nonexistent Card").is_none());
    }

    #[test]
    fn test_search_by_type() {
        let dir = tempfile::tempdir().unwrap();
        let cache_path = dir.path().join("test.bin");
        write_test_cache(&cache_path);

        let store = CardStore::load_from_cache(&cache_path).unwrap();
        let mut query = CardQuery::new();
        query.card_type = Some(CardType::Creature);
        let results = store.search(&query);
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].name, "Grizzly Bears");
    }

    #[test]
    fn test_search_by_name() {
        let dir = tempfile::tempdir().unwrap();
        let cache_path = dir.path().join("test.bin");
        write_test_cache(&cache_path);

        let store = CardStore::load_from_cache(&cache_path).unwrap();
        let mut query = CardQuery::new();
        query.name_contains = Some("bolt".to_string());
        let results = store.search(&query);
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].name, "Lightning Bolt");
    }

    #[test]
    fn test_into_registry() {
        let dir = tempfile::tempdir().unwrap();
        let cache_path = dir.path().join("test.bin");
        write_test_cache(&cache_path);

        let store = CardStore::load_from_cache(&cache_path).unwrap();
        let registry = store.into_registry();
        assert_eq!(registry.len(), 2);
        assert!(registry.contains_key(&CardId(1)));
    }
}
