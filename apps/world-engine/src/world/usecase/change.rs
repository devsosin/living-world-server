//! 검증을 통과한 행동이 낳을 상태 변경(적용 전)과 거절 사유.

use living_world_domain::time::{GameTime, Position};
use living_world_protocol::{ErrorCode, EventBody};
use living_world_rules::movement::Travel;

/// 거절 사유 (최신 `state_version` 은 거절을 만드는 쪽이 붙인다).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Rejection {
    pub code: ErrorCode,
    pub message: String,
}

impl Rejection {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Rejection {
        Rejection {
            code,
            message: message.into(),
        }
    }
}

/// 행동이 예약 작업에 미치는 영향.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum JobEffect {
    /// 이 이동을 진행 상태로 올리고 도착 작업과 첫 조우 판정을 예약한다.
    StartTravel(Travel),
    /// 예약된 이동 도착과 조우 판정을 지운다.
    CancelArrival,
}

/// 적용할 변경: 새 위치, 확정 이벤트, 시간이 걸리는 행동이면 (시작, 끝) 게임 시각, 예약 작업 영향.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Change {
    pub position: Position,
    pub body: EventBody,
    pub text: String,
    pub timing: Option<(GameTime, GameTime)>,
    pub job: JobEffect,
}
