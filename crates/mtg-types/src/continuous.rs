use serde::{Deserialize, Serialize};

use crate::ability::{CardFilter, KeywordAbility};
use crate::card::CardType;
use crate::color::Color;
use crate::object::GameObjectId;
use crate::player::PlayerId;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContinuousEffect {
    pub source: GameObjectId,
    pub effect_type: ContinuousEffectType,
    pub timestamp: u64,
    pub duration: EffectDuration,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ContinuousEffectType {
    ChangeControl {
        target: GameObjectId,
        new_controller: PlayerId,
    },
    GrantAbility {
        target: EffectTarget,
        ability: KeywordAbility,
    },
    RemoveAbility {
        target: EffectTarget,
        ability: KeywordAbility,
    },
    RemoveAllAbilities {
        target: EffectTarget,
    },
    SetPT {
        target: EffectTarget,
        power: i32,
        toughness: i32,
    },
    ModifyPT {
        target: EffectTarget,
        power: i32,
        toughness: i32,
    },
    /// Cost reduction: "X spells you cast cost {N} less to cast"
    CostReduction {
        /// Which spells are affected (by color, type, etc.)
        affected_color: Option<Color>,
        affected_type: Option<CardType>,
        /// How much generic mana to reduce
        reduction: u32,
        /// Who benefits
        controller: PlayerId,
    },
}

impl ContinuousEffectType {
    pub fn layer(&self) -> u8 {
        match self {
            ContinuousEffectType::ChangeControl { .. } => 2,
            ContinuousEffectType::GrantAbility { .. }
            | ContinuousEffectType::RemoveAbility { .. }
            | ContinuousEffectType::RemoveAllAbilities { .. } => 6,
            ContinuousEffectType::SetPT { .. } => 72,
            ContinuousEffectType::ModifyPT { .. } => 73,
            ContinuousEffectType::CostReduction { .. } => 99,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum EffectTarget {
    Specific(GameObjectId),
    AllMatching(CardFilter),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EffectDuration {
    WhileSourceOnBattlefield,
    EndOfTurn,
    Permanent,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectiveStats {
    pub power: i32,
    pub toughness: i32,
    pub controller: PlayerId,
    pub keywords: Vec<KeywordAbility>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_layer_ordering() {
        let control = ContinuousEffectType::ChangeControl {
            target: GameObjectId(1),
            new_controller: PlayerId(1),
        };
        let grant = ContinuousEffectType::GrantAbility {
            target: EffectTarget::Specific(GameObjectId(1)),
            ability: KeywordAbility::Flying,
        };
        let set_pt = ContinuousEffectType::SetPT {
            target: EffectTarget::Specific(GameObjectId(1)),
            power: 0,
            toughness: 1,
        };
        let modify_pt = ContinuousEffectType::ModifyPT {
            target: EffectTarget::Specific(GameObjectId(1)),
            power: 1,
            toughness: 1,
        };
        assert!(control.layer() < grant.layer());
        assert!(grant.layer() < set_pt.layer());
        assert!(set_pt.layer() < modify_pt.layer());
    }

    #[test]
    fn test_continuous_effect_serde() {
        let effect = ContinuousEffect {
            source: GameObjectId(1),
            effect_type: ContinuousEffectType::ModifyPT {
                target: EffectTarget::Specific(GameObjectId(2)),
                power: 3,
                toughness: 3,
            },
            timestamp: 1,
            duration: EffectDuration::EndOfTurn,
        };
        let json = serde_json::to_string(&effect).unwrap();
        let back: ContinuousEffect = serde_json::from_str(&json).unwrap();
        assert_eq!(effect, back);
    }
}
