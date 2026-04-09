use serde::{Deserialize, Serialize};

use crate::action::Action;
use crate::object::GameObjectId;
use crate::player::PlayerId;
use crate::zone::Zone;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
pub enum GameError {
    #[error("not player {0:?}'s turn to act")]
    NotYourTurn(PlayerId),
    #[error("player {0:?} does not have priority")]
    NoPriority(PlayerId),
    #[error("action {0:?} is not legal in the current game state")]
    IllegalAction(Action),
    #[error("object {0:?} not found")]
    ObjectNotFound(GameObjectId),
    #[error("object {0:?} is not in zone {1:?}")]
    WrongZone(GameObjectId, Zone),
    #[error("insufficient mana to pay cost")]
    InsufficientMana,
    #[error("cannot play another land this turn")]
    NoLandPlaysRemaining,
    #[error("cannot cast sorcery-speed spell now")]
    SorcerySpeedOnly,
    #[error("invalid target: {0}")]
    InvalidTarget(String),
    #[error("creature has summoning sickness")]
    SummoningSickness,
    #[error("creature is already tapped")]
    AlreadyTapped,
    #[error("no valid attackers declared")]
    NoValidAttackers,
    #[error("invalid blocker assignment: {0}")]
    InvalidBlocker(String),
    #[error("game is already over")]
    GameOver,
    #[error("player {0:?} has already lost")]
    PlayerAlreadyLost(PlayerId),
    #[error("engine requires a choice from player {0:?}: {1}")]
    ChoiceRequired(PlayerId, String),
    #[error("not yet implemented: {0}")]
    NotYetImplemented(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_error_display() {
        let err = GameError::InsufficientMana;
        assert_eq!(err.to_string(), "insufficient mana to pay cost");
    }

    #[test]
    fn test_error_serde_roundtrip() {
        let err = GameError::NotYourTurn(PlayerId(1));
        let json = serde_json::to_string(&err).unwrap();
        let back: GameError = serde_json::from_str(&json).unwrap();
        assert_eq!(err, back);
    }
}
