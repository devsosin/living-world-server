//! 진행 중인 이동.

use living_world_domain::ids::{LocationId, RouteId};
use living_world_domain::time::GameTime;
use serde::{Deserialize, Serialize};

/// 진행 중인 이동. 현재 위치는 시계와 두 시각으로 계산하고, 도착 판정은 서버가 한다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Movement {
    pub route: RouteId,
    pub from: LocationId,
    pub to: LocationId,
    pub started_at_seconds: GameTime,
    pub arrives_at_seconds: GameTime,
}
