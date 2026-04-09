use serde::{Deserialize, Serialize};

use crate::ability::TriggerCondition;
use crate::action::Target;
use crate::effect::Effect;
use crate::object::GameObjectId;
use crate::player::PlayerId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct StackItemId(pub u64);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StackItem {
    pub id: StackItemId,
    pub kind: StackItemKind,
    pub controller: PlayerId,
    pub targets: Vec<Target>,
    pub source: GameObjectId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum StackItemKind {
    Spell {
        object_id: GameObjectId,
        effect: Effect,
    },
    ActivatedAbility {
        ability_index: usize,
        effect: Effect,
    },
    TriggeredAbility {
        trigger: TriggerCondition,
        effect: Effect,
    },
}

impl StackItem {
    pub fn effect(&self) -> &Effect {
        match &self.kind {
            StackItemKind::Spell { effect, .. } => effect,
            StackItemKind::ActivatedAbility { effect, .. } => effect,
            StackItemKind::TriggeredAbility { effect, .. } => effect,
        }
    }

    pub fn description(&self) -> String {
        match &self.kind {
            StackItemKind::Spell { .. } => "Spell".to_string(),
            StackItemKind::ActivatedAbility { ability_index, .. } => {
                format!("Activated ability #{}", ability_index)
            }
            StackItemKind::TriggeredAbility { .. } => "Triggered ability".to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effect::{DamageAmount, TargetRef};

    #[test]
    fn test_stack_item_serde_roundtrip() {
        let item = StackItem {
            id: StackItemId(1),
            kind: StackItemKind::Spell {
                object_id: GameObjectId(42),
                effect: Effect::Damage {
                    amount: DamageAmount::Fixed(3),
                    target: TargetRef::Chosen(0),
                },
            },
            controller: PlayerId(0),
            targets: vec![Target::Player(PlayerId(1))],
            source: GameObjectId(42),
        };
        let json = serde_json::to_string(&item).unwrap();
        let back: StackItem = serde_json::from_str(&json).unwrap();
        assert_eq!(item, back);
    }

    #[test]
    fn test_stack_item_effect_accessor() {
        let item = StackItem {
            id: StackItemId(1),
            kind: StackItemKind::ActivatedAbility {
                ability_index: 0,
                effect: Effect::NoEffect,
            },
            controller: PlayerId(0),
            targets: vec![],
            source: GameObjectId(1),
        };
        assert_eq!(*item.effect(), Effect::NoEffect);
    }
}
