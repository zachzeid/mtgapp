use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::card::CardId;
use crate::player::PlayerId;
use crate::zone::Zone;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct GameObjectId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CounterType {
    PlusOnePlusOne,
    MinusOneMinusOne,
    Loyalty,
    Poison,
    Charge,
    Time,
    Custom(u32),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameObject {
    pub id: GameObjectId,
    pub card_id: CardId,
    pub owner: PlayerId,
    pub controller: PlayerId,
    pub zone: Zone,
    pub tapped: bool,
    pub summoning_sick: bool,
    pub damage_marked: u32,
    pub counters: HashMap<CounterType, u32>,
    pub attached_to: Option<GameObjectId>,
    pub attachments: Vec<GameObjectId>,
    pub times_cast_from_command: u32,
    pub is_token: bool,
    pub power_modifier: i32,
    pub toughness_modifier: i32,
}

impl GameObject {
    pub fn new(id: GameObjectId, card_id: CardId, owner: PlayerId, zone: Zone) -> Self {
        Self {
            id,
            card_id,
            owner,
            controller: owner,
            zone,
            tapped: false,
            summoning_sick: true,
            damage_marked: 0,
            counters: HashMap::new(),
            attached_to: None,
            attachments: vec![],
            times_cast_from_command: 0,
            is_token: false,
            power_modifier: 0,
            toughness_modifier: 0,
        }
    }

    pub fn counter_count(&self, counter_type: CounterType) -> u32 {
        self.counters.get(&counter_type).copied().unwrap_or(0)
    }

    pub fn add_counters(&mut self, counter_type: CounterType, count: u32) {
        *self.counters.entry(counter_type).or_insert(0) += count;
    }

    pub fn remove_counters(&mut self, counter_type: CounterType, count: u32) {
        if let Some(current) = self.counters.get_mut(&counter_type) {
            *current = current.saturating_sub(count);
            if *current == 0 {
                self.counters.remove(&counter_type);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_game_object_new() {
        let obj = GameObject::new(GameObjectId(1), CardId(100), PlayerId(0), Zone::Battlefield);
        assert_eq!(obj.controller, PlayerId(0));
        assert!(!obj.tapped);
        assert!(obj.summoning_sick);
        assert_eq!(obj.damage_marked, 0);
    }

    #[test]
    fn test_counters() {
        let mut obj = GameObject::new(GameObjectId(1), CardId(100), PlayerId(0), Zone::Battlefield);
        obj.add_counters(CounterType::PlusOnePlusOne, 3);
        assert_eq!(obj.counter_count(CounterType::PlusOnePlusOne), 3);
        obj.remove_counters(CounterType::PlusOnePlusOne, 2);
        assert_eq!(obj.counter_count(CounterType::PlusOnePlusOne), 1);
        obj.remove_counters(CounterType::PlusOnePlusOne, 5);
        assert_eq!(obj.counter_count(CounterType::PlusOnePlusOne), 0);
    }

    #[test]
    fn test_serde_roundtrip() {
        let obj = GameObject::new(GameObjectId(42), CardId(7), PlayerId(1), Zone::Hand);
        let json = serde_json::to_string(&obj).unwrap();
        let back: GameObject = serde_json::from_str(&json).unwrap();
        assert_eq!(obj, back);
    }
}
