//! 부대 규칙 오류 → 거절 코드.

use living_world_rules::army::{ArmyCommandError, RecruitError};

use super::code::ErrorCode;
use crate::trade::RecruitBlock;

impl From<&ArmyCommandError> for ErrorCode {
    fn from(error: &ArmyCommandError) -> ErrorCode {
        match error {
            ArmyCommandError::Full { .. } => ErrorCode::SquadFull,
            ArmyCommandError::DuplicateUnit(_) | ArmyCommandError::NotMercenary(_) => {
                ErrorCode::InvalidAction
            }
            ArmyCommandError::NotInArmy(_) | ArmyCommandError::NotPending(_) => {
                ErrorCode::TargetNotFound
            }
        }
    }
}

impl From<&RecruitError> for ErrorCode {
    fn from(error: &RecruitError) -> ErrorCode {
        match error {
            RecruitError::LevelTooLow { .. } => ErrorCode::LevelTooLow,
            RecruitError::SquadFull => ErrorCode::SquadFull,
            RecruitError::NotEnoughGold { .. } => ErrorCode::NotEnoughGold,
        }
    }
}

impl From<&RecruitError> for RecruitBlock {
    fn from(error: &RecruitError) -> RecruitBlock {
        match error {
            RecruitError::LevelTooLow { .. } => RecruitBlock::LevelTooLow,
            RecruitError::SquadFull => RecruitBlock::SquadFull,
            RecruitError::NotEnoughGold { .. } => RecruitBlock::NotEnoughGold,
        }
    }
}
