use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::card::CardId;
use crate::format::Format;

/// Per-printing metadata for a card (not used by the engine, used by UI/API).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardMetadata {
    pub card_id: CardId,
    pub set_code: String,
    pub set_name: String,
    pub rarity: Rarity,
    pub collector_number: String,
    pub artist: String,
    pub flavor_text: Option<String>,
    pub image_uri: Option<String>,
    pub legalities: HashMap<Format, Legality>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Rarity {
    Common,
    Uncommon,
    Rare,
    Mythic,
    Special,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Legality {
    Legal,
    Banned,
    Restricted,
    NotLegal,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_metadata_serde_roundtrip() {
        let meta = CardMetadata {
            card_id: CardId(1),
            set_code: "M21".to_string(),
            set_name: "Core Set 2021".to_string(),
            rarity: Rarity::Common,
            collector_number: "123".to_string(),
            artist: "John Avon".to_string(),
            flavor_text: Some("A big bear.".to_string()),
            image_uri: None,
            legalities: HashMap::new(),
        };
        let json = serde_json::to_string(&meta).unwrap();
        let back: CardMetadata = serde_json::from_str(&json).unwrap();
        assert_eq!(meta, back);
    }
}
