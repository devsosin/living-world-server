//! 사건 규칙 오류.

use living_world_domain::event::{ContributionKind, EventState};
use thiserror::Error;

/// 사건 전이·기여를 받아들일 수 없는 이유.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum EventError {
    #[error("사건 상태 {0:?} 에서는 이 전이를 할 수 없다")]
    InvalidTransition(EventState),
    #[error("진행 중인 사건이 아니다 ({0:?})")]
    NotActive(EventState),
    #[error("해결 시한이 지났다")]
    PastDeadline,
    #[error("이 사건은 {0:?} 기여를 받지 않는다")]
    NotAccepted(ContributionKind),
    #[error("기여량은 0 보다 커야 한다")]
    ZeroAmount,
    #[error("알 수 없는 사건 템플릿: {0}")]
    UnknownTemplate(&'static str),
}
