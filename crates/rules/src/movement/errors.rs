//! 이동 오류.

use living_world_domain::ids::{LocationId, RouteId};
use thiserror::Error;

/// 이동 요청·취소 거부 사유.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum MoveError {
    #[error("전투 중에는 이동할 수 없다")]
    InCombat,
    #[error("이미 이동 중이다")]
    AlreadyMoving,
    #[error("이동 중이 아니다")]
    NotMoving,
    #[error("이미 도착 시각이 지났다")]
    AlreadyArrived,
    #[error("현재 위치와 같은 장소다: {0:?}")]
    SameLocation(LocationId),
    #[error("지도에 없는 장소: {0:?}")]
    UnknownLocation(LocationId),
    #[error("{from:?} 에서 {to:?} 로 바로 이어진 경로가 없다")]
    NotAdjacent { from: LocationId, to: LocationId },
    #[error("지도 위 지점에서는 장소로 바로 갈 수 없다 (move_to_point 를 쓴다)")]
    NotAtNode,
    #[error("경로 {0:?} 가 차단됐다")]
    RouteBlocked(RouteId),
    #[error("위치 데이터가 지도와 맞지 않는다")]
    InconsistentPosition,
    #[error("목적지가 지도 범위 밖이다")]
    OutOfBounds,
    #[error("목적지에 갈 수 없다: 이 이동 수단으로 설 수 없는 곳이거나 길이 없다")]
    Unreachable,
    #[error("이미 목적지에 있다")]
    AlreadyThere,
}
