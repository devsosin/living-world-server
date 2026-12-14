//! 규칙의 단계 보고(`rules::war::WarReport`) → 프로토콜 `war_report` 본문.
//!
//! 계약상 `front` 의 뜻: 0~1 실수 = 규칙 `front` ÷ 1000 = **공격측(`sides[0]`)이 차지한 전선의 몫**.
//! 0.5 에서 시작해 1.0 이면 방어측 거점까지 밀려 점령, 0.0 이면 공격측이 출발선까지 밀려 방어 성공이다.
//! `sides[0]` 은 언제나 공격측, `sides[1]` 은 방어측이다. 사기는 0~100 정수.

use living_world_domain::ids::EventId;
use living_world_protocol::{
    EventBody, WarOutcome as WireOutcome, WarSide as WireSide, WarStatus as WireStatus,
    WorldEventId,
};
use living_world_rules::war::{FRONT_MAX, SideReport, WarOutcome, WarReport, WarStatus};

/// 단계 보고를 이벤트 본문으로 바꾼다.
pub(super) fn body(event: &EventId, report: &WarReport) -> EventBody {
    EventBody::WarReport {
        event_id: WorldEventId(event.0.clone()),
        phase: report.phase,
        sides: report.sides.iter().map(side).collect(),
        front: front_ratio(report.front),
        status: match report.status {
            WarStatus::Ongoing => WireStatus::Ongoing,
            WarStatus::Ended => WireStatus::Ended,
        },
        outcome: report.outcome.map(outcome),
    }
}

/// 규칙 전선(0~1000) → 계약 전선(0~1).
fn front_ratio(front: i64) -> f64 {
    front.clamp(0, FRONT_MAX) as f64 / FRONT_MAX as f64
}

fn side(report: &SideReport) -> WireSide {
    WireSide {
        faction: report.faction.clone(),
        troops: report.troops,
        morale: report.morale.min(100),
        losses: report.losses,
    }
}

fn outcome(result: WarOutcome) -> WireOutcome {
    match result {
        WarOutcome::DefenseHeld => WireOutcome::DefenseHeld,
        WarOutcome::Occupied => WireOutcome::Occupied,
        WarOutcome::Truce => WireOutcome::Truce,
    }
}
