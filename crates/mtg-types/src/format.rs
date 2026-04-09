use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Format {
    Standard,
    Modern,
    Pioneer,
    Legacy,
    Vintage,
    Commander,
    Pauper,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FormatRules {
    pub format: Format,
    pub starting_life: i32,
    pub min_deck_size: u32,
    pub max_deck_size: Option<u32>,
    pub max_copies: u32,
    pub use_commander: bool,
    pub commander_damage_lethal: Option<u32>,
    pub max_players: u8,
}

impl FormatRules {
    pub fn standard() -> Self {
        Self {
            format: Format::Standard,
            starting_life: 20,
            min_deck_size: 60,
            max_deck_size: None,
            max_copies: 4,
            use_commander: false,
            commander_damage_lethal: None,
            max_players: 2,
        }
    }

    pub fn commander() -> Self {
        Self {
            format: Format::Commander,
            starting_life: 40,
            min_deck_size: 100,
            max_deck_size: Some(100),
            max_copies: 1,
            use_commander: true,
            commander_damage_lethal: Some(21),
            max_players: 4,
        }
    }

    pub fn modern() -> Self {
        Self {
            format: Format::Modern,
            starting_life: 20,
            min_deck_size: 60,
            max_deck_size: None,
            max_copies: 4,
            use_commander: false,
            commander_damage_lethal: None,
            max_players: 2,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_commander_rules() {
        let rules = FormatRules::commander();
        assert_eq!(rules.starting_life, 40);
        assert_eq!(rules.min_deck_size, 100);
        assert_eq!(rules.max_copies, 1);
        assert!(rules.use_commander);
        assert_eq!(rules.commander_damage_lethal, Some(21));
    }

    #[test]
    fn test_standard_rules() {
        let rules = FormatRules::standard();
        assert_eq!(rules.starting_life, 20);
        assert_eq!(rules.min_deck_size, 60);
        assert!(!rules.use_commander);
    }
}
