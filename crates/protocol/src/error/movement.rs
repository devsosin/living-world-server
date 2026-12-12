//! 이동 규칙 오류 → 거절 코드.

use living_world_rules::movement::MoveError;

use super::code::ErrorCode;

impl From<&MoveError> for ErrorCode {
    fn from(error: &MoveError) -> ErrorCode {
        match error {
            MoveError::AlreadyMoving => ErrorCode::AlreadyMoving,
            MoveError::Unreachable => ErrorCode::Unreachable,
            MoveError::OutOfBounds | MoveError::AlreadyThere | MoveError::NotAtNode => {
                ErrorCode::InvalidAction
            }
            MoveError::NotMoving => ErrorCode::NotMoving,
            MoveError::NotAdjacent { .. } => ErrorCode::NotAdjacent,
            MoveError::UnknownLocation(_) => ErrorCode::TargetNotFound,
            MoveError::InCombat
            | MoveError::AlreadyArrived
            | MoveError::SameLocation(_)
            | MoveError::RouteBlocked(_)
            | MoveError::InconsistentPosition => ErrorCode::InvalidAction,
        }
    }
}
