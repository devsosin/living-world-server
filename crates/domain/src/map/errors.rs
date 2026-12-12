//! 지도 검증 오류.

use thiserror::Error;

use crate::ids::{LocationId, RegionId, RouteId};

/// 지도 데이터 검증 실패.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum MapError {
    #[error("지역 ID 중복: {0:?}")]
    DuplicateRegion(RegionId),
    #[error("장소 ID 중복: {0:?}")]
    DuplicateLocation(LocationId),
    #[error("경로 ID 중복: {0:?}")]
    DuplicateRoute(RouteId),
    #[error("장소 {location:?} 의 지역 {region:?} 이 없다")]
    UnknownRegion {
        location: LocationId,
        region: RegionId,
    },
    #[error("경로 {route:?} 의 끝 {location:?} 이 없다")]
    UnknownRouteEnd {
        route: RouteId,
        location: LocationId,
    },
    #[error("경로 {0:?} 의 양 끝이 같다")]
    RouteLoop(RouteId),
    #[error("경로 {0:?} 의 양 끝 좌표가 같아 길이가 0 이다")]
    ZeroLength(RouteId),
    #[error("시작 위치 {0:?} 가 지도에 없다")]
    UnknownStart(LocationId),
    #[error("장소 {0:?} 에 시작 위치에서 도달할 수 없다")]
    Unreachable(LocationId),
    #[error("지형 격자 크기 {0} 이 허용 범위(1~MAX_GRID_SIZE)를 벗어났다")]
    TerrainSize(u32),
    #[error("지형 사각형 #{0} 이 격자 밖이거나 순서가 틀렸다")]
    TerrainRect(usize),
    #[error("장소 {0:?} 가 지도 범위 밖이다")]
    LocationOutOfBounds(LocationId),
    #[error("장소 {0:?} 가 통행 불가 지형(물) 위에 있다")]
    LocationOnWater(LocationId),
}
