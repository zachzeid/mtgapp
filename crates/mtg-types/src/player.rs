use serde::{Deserialize, Serialize};

use crate::card::CardId;
use crate::mana::ManaPool;
use crate::object::GameObjectId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PlayerId(pub u8);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Player {
    pub id: PlayerId,
    pub name: String,
    pub life: i32,
    pub mana_pool: ManaPool,
    pub poison_counters: u32,
    pub library: Vec<GameObjectId>,
    pub hand: Vec<GameObjectId>,
    pub graveyard: Vec<GameObjectId>,
    pub lands_played_this_turn: u32,
    pub max_land_plays: u32,
    pub has_drawn_this_turn: bool,
    pub commander: Option<CardId>,
    pub commander_damage_received: std::collections::HashMap<CardId, u32>,
    pub has_lost: bool,
}

impl Player {
    pub fn new(id: PlayerId, name: String, starting_life: i32) -> Self {
        Self {
            id,
            name,
            life: starting_life,
            mana_pool: ManaPool::new(),
            poison_counters: 0,
            library: vec![],
            hand: vec![],
            graveyard: vec![],
            lands_played_this_turn: 0,
            max_land_plays: 1,
            has_drawn_this_turn: false,
            commander: None,
            commander_damage_received: std::collections::HashMap::new(),
            has_lost: false,
        }
    }

    pub fn can_play_land(&self) -> bool {
        self.lands_played_this_turn < self.max_land_plays
    }

    pub fn remaining_land_plays(&self) -> u32 {
        self.max_land_plays
            .saturating_sub(self.lands_played_this_turn)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_player_new() {
        let p = Player::new(PlayerId(0), "Alice".to_string(), 20);
        assert_eq!(p.life, 20);
        assert_eq!(p.poison_counters, 0);
        assert!(p.library.is_empty());
        assert!(!p.has_lost);
    }

    #[test]
    fn test_land_plays() {
        let mut p = Player::new(PlayerId(0), "Alice".to_string(), 20);
        assert!(p.can_play_land());
        p.lands_played_this_turn = 1;
        assert!(!p.can_play_land());
    }

    #[test]
    fn test_serde_roundtrip() {
        let p = Player::new(PlayerId(0), "Alice".to_string(), 20);
        let json = serde_json::to_string(&p).unwrap();
        let back: Player = serde_json::from_str(&json).unwrap();
        assert_eq!(p, back);
    }
}
