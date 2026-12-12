//! 부대 규칙 오류 → 거절 코드.

use living_world_rules::army::ArmyCommandError;

use super::code::ErrorCode;

impl From<&ArmyCommandError> for ErrorCode {
    fn from(error: &ArmyCommandError) -> ErrorCode {
        match error {
            ArmyCommandError::Full { .. } => ErrorCode::SquadFull,
            ArmyCommandError::DuplicateUnit(_) => ErrorCode::InvalidAction,
            ArmyCommandError::NotInArmy(_) | ArmyCommandError::NotPending(_) => {
                ErrorCode::TargetNotFound
            }
        }
    }
}
