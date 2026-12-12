//! 길찾기 오류.

use living_world_domain::map::MapPoint;
use thiserror::Error;

/// 길찾기 실패.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum PathError {
    #[error("지점 {0:?} 이 지도 범위 밖이다")]
    OutOfBounds(MapPoint),
    #[error("지점 {0:?} 은 이 이동 수단으로 설 수 없는 곳이다")]
    Impassable(MapPoint),
    #[error("도달할 수 없다")]
    Unreachable,
}
