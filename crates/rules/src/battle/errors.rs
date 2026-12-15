//! 전투 오류.

use thiserror::Error;

use super::formation::FormationError;

/// 전투 시작·진행 오류.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum BattleError {
    #[error("플레이어 캐릭터가 없다")]
    NoPlayerCharacter,
    #[error("플레이어 캐릭터는 하나여야 한다")]
    MultiplePlayerCharacters,
    #[error("플레이어 캐릭터는 아군이어야 한다")]
    PlayerNotAllied,
    #[error("적이 없다")]
    NoOpponent,
    #[error("같은 ID 의 참가자가 둘 이상 있다")]
    DuplicateUnit,
    #[error("진형이 맞지 않는다: {0}")]
    Formation(#[from] FormationError),
    #[error("이미 끝난 전투다")]
    AlreadyFinished,
}
