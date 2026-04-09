use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Phase {
    Beginning,
    PreCombatMain,
    Combat,
    PostCombatMain,
    Ending,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Step {
    Untap,
    Upkeep,
    Draw,
    Main,
    BeginCombat,
    DeclareAttackers,
    DeclareBlockers,
    FirstStrikeDamage,
    CombatDamage,
    EndCombat,
    EndStep,
    Cleanup,
}

impl Step {
    pub fn has_priority(&self) -> bool {
        !matches!(self, Step::Untap | Step::Cleanup)
    }

    pub fn allows_sorcery_speed(&self) -> bool {
        matches!(self, Step::Main)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurnPhase {
    pub phase: Phase,
    pub step: Step,
}

impl TurnPhase {
    pub fn next(&self) -> Option<TurnPhase> {
        let next = match (self.phase, self.step) {
            (Phase::Beginning, Step::Untap) => (Phase::Beginning, Step::Upkeep),
            (Phase::Beginning, Step::Upkeep) => (Phase::Beginning, Step::Draw),
            (Phase::Beginning, Step::Draw) => (Phase::PreCombatMain, Step::Main),
            (Phase::PreCombatMain, Step::Main) => (Phase::Combat, Step::BeginCombat),
            (Phase::Combat, Step::BeginCombat) => (Phase::Combat, Step::DeclareAttackers),
            (Phase::Combat, Step::DeclareAttackers) => (Phase::Combat, Step::DeclareBlockers),
            (Phase::Combat, Step::DeclareBlockers) => (Phase::Combat, Step::CombatDamage),
            (Phase::Combat, Step::FirstStrikeDamage) => (Phase::Combat, Step::CombatDamage),
            (Phase::Combat, Step::CombatDamage) => (Phase::Combat, Step::EndCombat),
            (Phase::Combat, Step::EndCombat) => (Phase::PostCombatMain, Step::Main),
            (Phase::PostCombatMain, Step::Main) => (Phase::Ending, Step::EndStep),
            (Phase::Ending, Step::EndStep) => (Phase::Ending, Step::Cleanup),
            (Phase::Ending, Step::Cleanup) => return None,
            _ => return None,
        };
        Some(TurnPhase {
            phase: next.0,
            step: next.1,
        })
    }

    pub fn beginning_of_turn() -> Self {
        TurnPhase {
            phase: Phase::Beginning,
            step: Step::Untap,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_full_turn_progression() {
        let mut current = TurnPhase::beginning_of_turn();
        let expected_steps = vec![
            (Phase::Beginning, Step::Untap),
            (Phase::Beginning, Step::Upkeep),
            (Phase::Beginning, Step::Draw),
            (Phase::PreCombatMain, Step::Main),
            (Phase::Combat, Step::BeginCombat),
            (Phase::Combat, Step::DeclareAttackers),
            (Phase::Combat, Step::DeclareBlockers),
            (Phase::Combat, Step::CombatDamage),
            (Phase::Combat, Step::EndCombat),
            (Phase::PostCombatMain, Step::Main),
            (Phase::Ending, Step::EndStep),
            (Phase::Ending, Step::Cleanup),
        ];

        for (i, (expected_phase, expected_step)) in expected_steps.iter().enumerate() {
            assert_eq!(current.phase, *expected_phase, "step {i}: wrong phase");
            assert_eq!(current.step, *expected_step, "step {i}: wrong step");
            if let Some(next) = current.next() {
                current = next;
            } else {
                assert_eq!(
                    i,
                    expected_steps.len() - 1,
                    "turn ended too early at step {i}"
                );
            }
        }
    }

    #[test]
    fn test_priority_steps() {
        assert!(!Step::Untap.has_priority());
        assert!(Step::Upkeep.has_priority());
        assert!(Step::Draw.has_priority());
        assert!(Step::Main.has_priority());
        assert!(!Step::Cleanup.has_priority());
    }

    #[test]
    fn test_sorcery_speed() {
        assert!(Step::Main.allows_sorcery_speed());
        assert!(!Step::Upkeep.allows_sorcery_speed());
        assert!(!Step::BeginCombat.allows_sorcery_speed());
    }
}
