//! 길찾기 결과: 꺾은선 경로와 구간별 거리·소요 시간.

use living_world_domain::map::MapPoint;
use serde::{Deserialize, Serialize};

use super::mode::MovementMode;

/// 꺾은선의 한 구간.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TravelSegment {
    pub distance_km: f64,
    /// 소요 게임 초 (이동 수단 배율·지형·도로 반영).
    pub seconds: u64,
}

/// 출발점에서 목적지까지의 꺾은선 경로. 계산에 쓴 이동 수단을 함께 기록한다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TravelPath {
    pub mode: MovementMode,
    /// 꺾임점 목록 (첫 점 = 출발, 끝 점 = 목적지). 길이 = 구간 수 + 1.
    pub points: Vec<MapPoint>,
    pub segments: Vec<TravelSegment>,
}

impl TravelPath {
    /// 전체 소요 게임 초.
    pub fn total_seconds(&self) -> u64 {
        self.segments.iter().map(|segment| segment.seconds).sum()
    }

    /// 전체 거리 (km).
    pub fn total_distance_km(&self) -> f64 {
        self.segments
            .iter()
            .map(|segment| segment.distance_km)
            .sum()
    }
}
