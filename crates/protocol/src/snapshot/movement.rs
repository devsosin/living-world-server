//! 진행 중인 이동.

use living_world_domain::ids::{LocationId, RouteId};
use living_world_domain::map::MapPoint;
use living_world_domain::time::GameTime;
use serde::{Deserialize, Serialize};

use crate::path::{ModeSwitch, MoveMode, PathView};

/// 진행 중인 이동. 도착 판정은 서버가 한다. `progress`·`point` 는 스냅샷을 만든 시각의 값이고,
/// 클라이언트는 그 뒤를 `clock` 과 두 시각으로 보간해 그린다.
///
/// `path` 는 항상 있다. 지점 이동(`move_to_point`)은 `route`·`from`·`to` 가 없고, 노선 이동
/// (`move_to_location`)은 한 구간짜리 `path` 와 함께 `route`·`from`·`to` 도 채운다.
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
    /// 스냅샷 시점에 쓰는 이동 수단. 도착 시각(`arrives_at_seconds`)은 이 수단과 `mode_switch` 를 반영한 값이고,
    /// `path.segments[*].seconds` 는 출발 때 수단 기준이라 전환 뒤에는 그대로 믿지 않는다. 옛 서버는 생략(= `walk`).
    #[serde(default)]
    pub mode: MoveMode,
    /// 달리는 중 스태미나가 바닥나 걷기로 돌아갈 예정이면 그 시각. 없으면 생략.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode_switch: Option<ModeSwitch>,
}
