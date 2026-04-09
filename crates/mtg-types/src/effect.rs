use serde::{Deserialize, Serialize};

use crate::object::CounterType;
use crate::zone::Zone;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TargetRef {
    Chosen(usize),
    Source,
    Controller,
    Each(crate::ability::CardFilter),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlayerRef {
    Controller,
    TargetPlayer(usize),
    EachOpponent,
    EachPlayer,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DamageAmount {
    Fixed(u32),
    SourcePower,
    X,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum LifeAmount {
    Fixed(u32),
    X,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Duration {
    EndOfTurn,
    UntilEndOfNextTurn,
    Permanent,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TokenSpec {
    pub name: String,
    pub card_types: Vec<crate::card::CardType>,
    pub subtypes: Vec<String>,
    pub power: i32,
    pub toughness: i32,
    pub color: crate::color::ColorSet,
    pub keywords: Vec<crate::ability::KeywordAbility>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Selector {
    Creatures(crate::ability::CardFilter),
    CardsInGraveyard(PlayerRef),
    Players,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Effect {
    Damage {
        amount: DamageAmount,
        target: TargetRef,
    },
    Destroy {
        target: TargetRef,
    },
    Exile {
        target: TargetRef,
    },
    ReturnToHand {
        target: TargetRef,
    },
    DrawCards {
        player: PlayerRef,
        count: u32,
    },
    Discard {
        player: PlayerRef,
        count: u32,
    },
    GainLife {
        player: PlayerRef,
        amount: LifeAmount,
    },
    LoseLife {
        player: PlayerRef,
        amount: LifeAmount,
    },
    Pump {
        target: TargetRef,
        power: i32,
        toughness: i32,
        duration: Duration,
    },
    CreateToken {
        controller: PlayerRef,
        token: TokenSpec,
        count: u32,
    },
    Counter {
        target: TargetRef,
    },
    Search {
        player: PlayerRef,
        zone: Zone,
        filter: crate::ability::CardFilter,
        destination: Zone,
    },
    Shuffle {
        player: PlayerRef,
    },
    AddMana {
        player: PlayerRef,
        mana: crate::mana::ManaCost,
    },
    PutCounters {
        target: TargetRef,
        counter_type: CounterType,
        count: u32,
    },
    RemoveCounters {
        target: TargetRef,
        counter_type: CounterType,
        count: u32,
    },
    Tap {
        target: TargetRef,
    },
    Untap {
        target: TargetRef,
    },
    Sequence(Vec<Effect>),
    Conditional {
        condition: crate::ability::Condition,
        then: Box<Effect>,
        otherwise: Option<Box<Effect>>,
    },
    ForEach {
        selector: Selector,
        effect: Box<Effect>,
    },
    Modal {
        modes: Vec<Effect>,
        choose: u32,
    },
    NoEffect,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_effect_serde_roundtrip() {
        let effect = Effect::Sequence(vec![
            Effect::Damage {
                amount: DamageAmount::Fixed(3),
                target: TargetRef::Chosen(0),
            },
            Effect::DrawCards {
                player: PlayerRef::Controller,
                count: 1,
            },
        ]);
        let json = serde_json::to_string(&effect).unwrap();
        let back: Effect = serde_json::from_str(&json).unwrap();
        assert_eq!(effect, back);
    }

    #[test]
    fn test_conditional_effect() {
        let effect = Effect::Conditional {
            condition: crate::ability::Condition::Threshold,
            then: Box::new(Effect::Damage {
                amount: DamageAmount::Fixed(5),
                target: TargetRef::Chosen(0),
            }),
            otherwise: Some(Box::new(Effect::Damage {
                amount: DamageAmount::Fixed(2),
                target: TargetRef::Chosen(0),
            })),
        };
        let json = serde_json::to_string(&effect).unwrap();
        let back: Effect = serde_json::from_str(&json).unwrap();
        assert_eq!(effect, back);
    }
}
