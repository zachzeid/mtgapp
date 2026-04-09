use serde::{Deserialize, Serialize};

use crate::color::Color;
use crate::mana::ManaCost;
use crate::object::GameObjectId;
use crate::player::PlayerId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AttackTarget {
    Player(PlayerId),
    Planeswalker(GameObjectId),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Choice {
    ChooseTargets(Vec<Target>),
    ChooseMode(Vec<usize>),
    ChooseOrder(Vec<GameObjectId>),
    ChooseCards(Vec<GameObjectId>),
    ChoosePlayer(PlayerId),
    ChooseYesNo(bool),
    ChooseNumber(u32),
    ChooseColor(Color),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Target {
    Player(PlayerId),
    Object(GameObjectId),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Action {
    PlayLand(GameObjectId),
    CastSpell(GameObjectId, Vec<Target>),
    ActivateAbility(GameObjectId, usize, Vec<Target>),
    DeclareAttackers(Vec<(GameObjectId, AttackTarget)>),
    DeclareBlockers(Vec<(GameObjectId, GameObjectId)>),
    OrderBlockers(GameObjectId, Vec<GameObjectId>),
    PassPriority,
    PayMana(ManaCost),
    MakeChoice(Choice),
    Concede,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_action_serde_roundtrip() {
        let actions = vec![
            Action::PlayLand(GameObjectId(1)),
            Action::PassPriority,
            Action::Concede,
            Action::DeclareAttackers(vec![(GameObjectId(2), AttackTarget::Player(PlayerId(1)))]),
        ];
        for action in actions {
            let json = serde_json::to_string(&action).unwrap();
            let back: Action = serde_json::from_str(&json).unwrap();
            assert_eq!(action, back);
        }
    }
}
