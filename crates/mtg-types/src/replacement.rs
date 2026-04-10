use serde::{Deserialize, Serialize};

use crate::ability::CardFilter;
use crate::card::CardId;
use crate::continuous::EffectDuration;
use crate::object::{CounterType, GameObjectId};
use crate::player::PlayerId;
use crate::zone::Zone;

/// A replacement effect that modifies events as they happen (rule 614).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplacementEffect {
    pub source: GameObjectId,
    pub replacement: ReplacementType,
    pub duration: EffectDuration,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReplacementType {
    /// "If this would go to [destination], go to [new_destination] instead"
    RedirectZone {
        affected_object: Option<GameObjectId>,
        original_destination: Zone,
        new_destination: Zone,
    },
    /// "Enters the battlefield tapped"
    EntersTapped { affected: ETBFilter },
    /// "Enters the battlefield with N counters"
    EntersWithCounters {
        affected: ETBFilter,
        counter_type: CounterType,
        count: u32,
    },
    /// "Prevent all damage that would be dealt to [target]"
    PreventDamage {
        target_object: Option<GameObjectId>,
        target_player: Option<PlayerId>,
    },
    /// Commander zone replacement (rule 903.9)
    CommanderZoneChoice {
        commander_card_id: CardId,
        owner: PlayerId,
    },
}

/// Filter for ETB replacement effects.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ETBFilter {
    /// The source permanent itself
    Source,
    /// All permanents matching a filter
    Matching(CardFilter),
}

/// Result of checking zone replacement effects.
#[derive(Debug, Clone)]
pub enum ZoneReplacementResult {
    /// Proceed with this destination (possibly changed from original).
    Proceed(Zone),
    /// A prompt is needed (commander zone choice).
    NeedsPrompt {
        obj_id: GameObjectId,
        original_destination: Zone,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_replacement_effect_serde() {
        let effect = ReplacementEffect {
            source: GameObjectId(1),
            replacement: ReplacementType::EntersTapped {
                affected: ETBFilter::Source,
            },
            duration: EffectDuration::WhileSourceOnBattlefield,
        };
        let json = serde_json::to_string(&effect).unwrap();
        let back: ReplacementEffect = serde_json::from_str(&json).unwrap();
        assert_eq!(effect, back);
    }
}
