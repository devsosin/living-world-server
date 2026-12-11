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
    #[error("경로 {0:?} 가 차단됐다")]
    RouteBlocked(RouteId),
    #[error("위치 데이터가 지도와 맞지 않는다")]
    InconsistentPosition,
}
