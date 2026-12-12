//! 진행 중인 이동.

use living_world_domain::ids::{LocationId, RouteId};
use living_world_domain::map::MapPoint;
use living_world_domain::time::GameTime;
use serde::{Deserialize, Serialize};

use crate::path::PathView;

/// 진행 중인 이동. 도착 판정은 서버가 한다. `progress`·`point` 는 스냅샷을 만든 시각의 값이고,
/// 클라이언트는 그 뒤를 `clock` 과 두 시각으로 보간해 그린다.
///
/// 지점 이동(`move_to_point`)은 `path` 에 꺾은선 경로가 있고 `route`·`from`·`to` 는 없다.
/// 노선 이동(`move_to_location`)은 당분간 `route`·`from`·`to` 를 채우고 `path` 는 없다
/// (노드 이동도 `path` 로 통일하는 것은 SRV-24).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Movement {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route: Option<RouteId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<LocationId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<LocationId>,
    /// 지점 이동의 서버 계산 경로 (`points[0]` = 출발 지점, 끝 점 = 목적지, 구간별 게임 초).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<PathView>,
    pub started_at_seconds: GameTime,
    pub arrives_at_seconds: GameTime,
    /// 스냅샷 시점의 진행률 0.0(출발)..1.0(도착 직전).
    pub progress: f64,
    /// 스냅샷 시점의 지도 위 좌표.
    pub point: MapPoint,
}
