//! 서버가 계산한 꺾은선 경로의 와이어 형태.

use living_world_domain::map::MapPoint;
use living_world_rules::movement::{TravelPath, TravelSegment};
use serde::{Deserialize, Serialize};

use super::mode::MoveMode;

/// 꺾은선의 한 구간 (`points[i]` → `points[i + 1]`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PathSegment {
    /// 구간 거리 (km, 좌표 1 단위 = 1 km).
    pub distance_km: f64,
    /// 구간 소요 게임 초 (지형·도로·이동 수단 반영).
    pub seconds: u64,
}

impl From<&TravelSegment> for PathSegment {
    fn from(segment: &TravelSegment) -> PathSegment {
        PathSegment {
            distance_km: segment.distance_km,
            seconds: segment.seconds,
        }
    }
}

/// 출발점에서 목적지까지의 꺾은선 경로. 클라이언트가 보낸 경로는 믿지 않고 항상 서버가 계산한다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PathView {
    /// 계산에 쓴 이동 수단.
    pub mode: MoveMode,
    /// 꺾임점 (첫 점 = 출발, 끝 점 = 목적지). 길이 = `segments` 길이 + 1.
    pub points: Vec<MapPoint>,
    pub segments: Vec<PathSegment>,
    /// `segments[*].seconds` 의 합 (게임 초).
    pub total_seconds: u64,
    /// `segments[*].distance_km` 의 합 (km).
    pub total_distance_km: f64,
}

impl From<&TravelPath> for PathView {
    fn from(path: &TravelPath) -> PathView {
        PathView {
            mode: path.mode.into(),
            points: path.points.clone(),
            segments: path.segments.iter().map(PathSegment::from).collect(),
            total_seconds: path.total_seconds(),
            total_distance_km: path.total_distance_km(),
        }
    }
}
