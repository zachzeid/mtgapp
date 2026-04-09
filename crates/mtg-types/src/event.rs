use serde::{Deserialize, Serialize};

use crate::action::Target;
use crate::card::CardId;
use crate::object::GameObjectId;
use crate::player::PlayerId;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum GameEvent {
    ObjectEnteredBattlefield {
        object_id: GameObjectId,
        controller: PlayerId,
    },
    ObjectDied {
        object_id: GameObjectId,
        card_id: CardId,
        owner: PlayerId,
    },
    DamageDealt {
        source: GameObjectId,
        target: Target,
        amount: u32,
        is_combat: bool,
    },
    LifeGained {
        player: PlayerId,
        amount: u32,
    },
    LifeLost {
        player: PlayerId,
        amount: u32,
    },
    SpellCast {
        object_id: GameObjectId,
        controller: PlayerId,
    },
    AbilityActivated {
        source: GameObjectId,
        controller: PlayerId,
    },
    CardDrawn {
        player: PlayerId,
    },
    ObjectTapped {
        object_id: GameObjectId,
    },
    ObjectUntapped {
        object_id: GameObjectId,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_event_serde_roundtrip() {
        let event = GameEvent::DamageDealt {
            source: GameObjectId(1),
            target: Target::Player(PlayerId(0)),
            amount: 3,
            is_combat: false,
        };
        let json = serde_json::to_string(&event).unwrap();
        let back: GameEvent = serde_json::from_str(&json).unwrap();
        assert_eq!(event, back);
    }
}
