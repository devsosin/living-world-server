//! 진행 중인 이동.

use living_world_domain::ids::{LocationId, RouteId};
use living_world_domain::map::MapPoint;
use living_world_domain::time::GameTime;
use serde::{Deserialize, Serialize};

/// 진행 중인 이동. 도착 판정은 서버가 한다. `progress`·`point` 는 스냅샷을 만든 시각의 값이고,
/// 클라이언트는 그 뒤를 `clock` 과 두 시각으로 보간해 그린다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Movement {
    pub route: RouteId,
    pub from: LocationId,
    pub to: LocationId,
    pub started_at_seconds: GameTime,
    pub arrives_at_seconds: GameTime,
    /// 스냅샷 시점의 진행률 0.0(출발)..1.0(도착 직전).
    pub progress: f64,
    /// 스냅샷 시점의 지도 위 좌표.
    pub point: MapPoint,
}
