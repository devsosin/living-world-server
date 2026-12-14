//! `cancel_move` 와 조우 정지: 경로 위 현재(또는 판정 시각의) 보간 지점에서 멈춘다.

use living_world_domain::map::MapPoint;
use living_world_domain::time::{GameTime, Position};

use super::errors::MoveError;
use super::travel::{Travel, TravelKind};

/// 멈춤 결과: 멈춘 위치와 그 좌표.
#[derive(Debug, Clone, PartialEq)]
pub struct CancelOutcome {
    /// 취소 뒤 `Character.position` 에 기록할 값: 노선이면 경로 위 정지, 지점 이동이면 `AtPoint`.
    pub position: Position,
    /// 멈춘 곳의 지도 좌표.
    pub point: MapPoint,
    /// 출발 이후 흐른 게임 초.
    pub elapsed_seconds: u64,
    /// 진행률 0.0..1.0.
    pub fraction: f64,
}

/// 이동을 `now` 에 멈췄을 때의 정지 지점. 도착 시각이 지났다면 멈출 수 없다.
///
/// # Errors
/// 도착 시각 이후면 `MoveError::AlreadyArrived`.
pub fn cancel(travel: &Travel, now: GameTime) -> Result<CancelOutcome, MoveError> {
    let elapsed_seconds = now.seconds_since(travel.departed_at);
    if elapsed_seconds >= travel.total_seconds() {
        return Err(MoveError::AlreadyArrived);
    }
    let sample = travel.sample_elapsed(elapsed_seconds);
    let position = match &travel.kind {
        TravelKind::Route { route, from, to } => Position::StoppedOnRoute {
            route: route.clone(),
            from: from.clone(),
            to: to.clone(),
            traveled_seconds: travel.walk_seconds_at(elapsed_seconds),
        },
        TravelKind::Free => Position::AtPoint {
            point: sample.point,
        },
    };
    Ok(CancelOutcome {
        position,
        point: sample.point,
        elapsed_seconds,
        fraction: travel.fraction(now),
    })
}
