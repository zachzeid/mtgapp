use serde::{Deserialize, Serialize};

use crate::ability::{TargetSpec, TriggerCondition};
use crate::effect::Effect;
use crate::object::GameObjectId;
use crate::player::PlayerId;
use crate::zone::Zone;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingTrigger {
    pub source: GameObjectId,
    pub controller: PlayerId,
    pub trigger: TriggerCondition,
    pub effect: Effect,
    pub target_spec: Option<TargetSpec>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnginePrompt {
    pub player: PlayerId,
    pub kind: PromptKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PromptKind {
    OrderTriggers(Vec<PendingTrigger>),
    ChooseTargets {
        trigger: PendingTrigger,
        spec: TargetSpec,
    },
    LegendaryChoice {
        name: String,
        options: Vec<GameObjectId>,
    },
    CommanderZoneChoice {
        commander_name: String,
        commander_obj_id: GameObjectId,
        original_destination: Zone,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_prompt_serde_roundtrip() {
        let prompt = EnginePrompt {
            player: PlayerId(0),
            kind: PromptKind::LegendaryChoice {
                name: "Thalia".to_string(),
                options: vec![GameObjectId(1), GameObjectId(2)],
            },
        };
        let json = serde_json::to_string(&prompt).unwrap();
        let back: EnginePrompt = serde_json::from_str(&json).unwrap();
        assert_eq!(prompt, back);
    }
}
