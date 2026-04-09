use serde::{Deserialize, Serialize};

use crate::color::ColorSet;
use crate::mana::ManaCost;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CardId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CardType {
    Land,
    Creature,
    Instant,
    Sorcery,
    Enchantment,
    Artifact,
    Planeswalker,
    Battle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Supertype {
    Basic,
    Legendary,
    Snow,
    World,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Card {
    pub id: CardId,
    pub name: String,
    pub mana_cost: ManaCost,
    pub supertypes: Vec<Supertype>,
    pub card_types: Vec<CardType>,
    pub subtypes: Vec<String>,
    pub oracle_text: String,
    pub power: Option<i32>,
    pub toughness: Option<i32>,
    pub loyalty: Option<i32>,
    pub color_identity: ColorSet,
    pub keywords: Vec<crate::ability::KeywordAbility>,
    pub abilities: Vec<crate::ability::AbilityDef>,
}

impl Card {
    pub fn is_creature(&self) -> bool {
        self.card_types.contains(&CardType::Creature)
    }

    pub fn is_land(&self) -> bool {
        self.card_types.contains(&CardType::Land)
    }

    pub fn is_instant(&self) -> bool {
        self.card_types.contains(&CardType::Instant)
    }

    pub fn is_sorcery(&self) -> bool {
        self.card_types.contains(&CardType::Sorcery)
    }

    pub fn is_legendary(&self) -> bool {
        self.supertypes.contains(&Supertype::Legendary)
    }

    pub fn has_flash(&self) -> bool {
        self.is_instant()
            || self
                .keywords
                .contains(&crate::ability::KeywordAbility::Flash)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ability::KeywordAbility;
    use crate::color::Color;

    fn test_creature() -> Card {
        Card {
            id: CardId(1),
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
        }
    }

    #[test]
    fn test_card_type_checks() {
        let bear = test_creature();
        assert!(bear.is_creature());
        assert!(!bear.is_land());
        assert!(!bear.is_instant());
        assert!(!bear.is_legendary());
    }

    #[test]
    fn test_card_serde_roundtrip() {
        let bear = test_creature();
        let json = serde_json::to_string(&bear).unwrap();
        let back: Card = serde_json::from_str(&json).unwrap();
        assert_eq!(bear, back);
    }

    #[test]
    fn test_flash_check() {
        let mut card = test_creature();
        assert!(!card.has_flash());
        card.keywords.push(KeywordAbility::Flash);
        assert!(card.has_flash());
    }
}
