//! 길찾기 오류 → 거절 코드.

use living_world_rules::movement::PathError;

use super::code::ErrorCode;

impl From<&PathError> for ErrorCode {
    fn from(error: &PathError) -> ErrorCode {
        match error {
            PathError::Unreachable | PathError::Impassable(_) => ErrorCode::Unreachable,
            PathError::OutOfBounds(_) => ErrorCode::InvalidAction,
        }
    }
}
