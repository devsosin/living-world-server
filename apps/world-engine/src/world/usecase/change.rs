//! 검증을 통과한 행동이 낳을 상태 변경(적용 전)과 거절 사유.

use living_world_domain::roamer::RoamerId;
use living_world_domain::time::{GameTime, Position};
use living_world_domain::unit::{Army, FormationCell, PendingTamed, Tactic};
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
    /// 개체에 접근하는 이동: `StartTravel` 과 같고 접근 대상을 함께 올린다.
    StartApproach(Travel, RoamerId),
    /// 진행 중인 이동의 수단을 바꾼다: 새 시간표로 도착·조우 판정·전환 예약을 다시 건다.
    ChangeMode(Travel),
    /// 예약된 이동 도착과 조우 판정을 지운다.
    CancelArrival,
    /// 예약 작업을 건드리지 않는다 (부대 관리).
    None,
}

/// 부대 관리가 낳는 새 편성과 보류 목록.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Roster {
    pub army: Army,
    pub pending: PendingTamed,
}

/// 적용할 변경: 새 위치, 확정 이벤트, 시간이 걸리는 행동이면 (시작, 끝) 게임 시각, 예약 작업 영향.
/// 부대 관리는 `roster`·`tactic` 도 바꾸고 이벤트가 둘 이상일 수 있다 (`after` 는 본 이벤트 뒤에 남는다).
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Change {
    pub position: Position,
    pub body: EventBody,
    pub text: String,
    pub timing: Option<(GameTime, GameTime)>,
    pub job: JobEffect,
    pub roster: Option<Roster>,
    pub tactic: Option<Tactic>,
    /// `set_formation`: 새 진형 전체 (빈 목록이면 해제).
    pub formation: Option<Vec<FormationCell>>,
    pub after: Vec<(String, EventBody)>,
}

impl Change {
    /// 시간이 걸리지 않고 위치를 바꾸지 않는 변경의 바탕 (이동 쪽은 필드를 모두 채운다).
    pub fn instant(position: Position, text: String, body: EventBody) -> Change {
        Change {
            position,
            body,
            text,
            timing: None,
            job: JobEffect::None,
            roster: None,
            tactic: None,
            formation: None,
            after: Vec::new(),
        }
    }
}
