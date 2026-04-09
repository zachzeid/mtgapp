use serde::{Deserialize, Serialize};

use crate::effect::Effect;
use crate::mana::ManaCost;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum KeywordAbility {
    Flying,
    Trample,
    Deathtouch,
    Lifelink,
    Haste,
    Vigilance,
    FirstStrike,
    DoubleStrike,
    Flash,
    Hexproof,
    Shroud,
    Menace,
    Reach,
    Ward,
    Indestructible,
    Defender,
    Fear,
    Intimidate,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActivatedAbility {
    pub mana_cost: ManaCost,
    pub tap_cost: bool,
    pub additional_costs: Vec<AdditionalCost>,
    pub effect: Effect,
    pub target: Option<TargetSpec>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TriggeredAbility {
    pub trigger: TriggerCondition,
    pub effect: Effect,
    pub target: Option<TargetSpec>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StaticAbility {
    pub effect: Effect,
    pub condition: Option<Condition>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AbilityDef {
    Keyword(KeywordAbility),
    Activated(ActivatedAbility),
    Triggered(TriggeredAbility),
    Static(StaticAbility),
    LuaScript(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AdditionalCost {
    Sacrifice(CardFilter),
    Discard(u32),
    PayLife(u32),
    RemoveCounters(crate::object::CounterType, u32),
    ExileFromGraveyard(u32),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TargetSpec {
    AnyTarget,
    Creature,
    Player,
    CreatureOrPlaneswalker,
    Permanent,
    Spell,
    Filtered(CardFilter),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardFilter {
    pub card_type: Option<crate::card::CardType>,
    pub color: Option<crate::color::Color>,
    pub controller: Option<ControllerFilter>,
    pub min_power: Option<i32>,
    pub max_cmc: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ControllerFilter {
    You,
    Opponent,
    Any,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Condition {
    ControlCreatures(u32),
    LifeAtOrBelow(i32),
    LifeAtOrAbove(i32),
    OpponentControlsMore(crate::card::CardType),
    Threshold,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TriggerCondition {
    EntersBattlefield(CardFilter),
    LeavesBattlefield(CardFilter),
    Dies(CardFilter),
    AttacksAlone,
    Attacks,
    BlockedBy,
    DealsCombatDamage,
    DealsDamageToPlayer,
    BeginningOfUpkeep,
    BeginningOfEndStep,
    CastSpell(CardFilter),
    DrawCard,
    LoseLife,
    GainLife,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effect::{DamageAmount, TargetRef};

    #[test]
    fn test_keyword_serde_roundtrip() {
        for kw in [
            KeywordAbility::Flying,
            KeywordAbility::Trample,
            KeywordAbility::Deathtouch,
            KeywordAbility::Haste,
        ] {
            let json = serde_json::to_string(&kw).unwrap();
            let back: KeywordAbility = serde_json::from_str(&json).unwrap();
            assert_eq!(kw, back);
        }
    }

    #[test]
    fn test_ability_def_serde() {
        let ability = AbilityDef::Activated(ActivatedAbility {
            mana_cost: ManaCost::parse("{1}{R}").unwrap(),
            tap_cost: true,
            additional_costs: vec![],
            effect: Effect::Damage {
                amount: DamageAmount::Fixed(2),
                target: TargetRef::Chosen(0),
            },
            target: Some(TargetSpec::AnyTarget),
        });
        let json = serde_json::to_string(&ability).unwrap();
        let back: AbilityDef = serde_json::from_str(&json).unwrap();
        assert_eq!(ability, back);
    }
}
