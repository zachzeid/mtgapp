use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Zone {
    Library,
    Hand,
    Battlefield,
    Graveyard,
    Stack,
    Exile,
    Command,
}

impl Zone {
    pub fn is_player_owned(&self) -> bool {
        matches!(self, Zone::Library | Zone::Hand | Zone::Graveyard)
    }

    pub fn is_public(&self) -> bool {
        matches!(
            self,
            Zone::Battlefield | Zone::Graveyard | Zone::Stack | Zone::Exile | Zone::Command
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_zone_serde_roundtrip() {
        let zones = [
            Zone::Library,
            Zone::Hand,
            Zone::Battlefield,
            Zone::Graveyard,
            Zone::Stack,
            Zone::Exile,
            Zone::Command,
        ];
        for zone in zones {
            let json = serde_json::to_string(&zone).unwrap();
            let back: Zone = serde_json::from_str(&json).unwrap();
            assert_eq!(zone, back);
        }
    }

    #[test]
    fn test_player_owned_zones() {
        assert!(Zone::Library.is_player_owned());
        assert!(Zone::Hand.is_player_owned());
        assert!(Zone::Graveyard.is_player_owned());
        assert!(!Zone::Battlefield.is_player_owned());
        assert!(!Zone::Stack.is_player_owned());
    }
}
