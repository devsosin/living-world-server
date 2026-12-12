//! 캐릭터·부대의 위치 (노드 위 / 지도 위 지점 / 경로 위 진행 / 지점 경로 위 진행 / 경로 위 정지).

use serde::{Deserialize, Serialize};

use super::game_time::GameTime;
use crate::ids::{LocationId, RouteId};
use crate::map::MapPoint;

/// 캐릭터·부대의 위치: 노드 위, 경로(간선) 위의 진행 지점, 또는 경로 위에서 멈춘 지점.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Position {
    /// 장소에 머무는 중.
    AtNode { location: LocationId },
    /// `from` 에서 `to` 로 이동 중. 진행률은 `departed_at` 과 현재 시각으로 계산한다.
    OnRoute {
        route: RouteId,
        from: LocationId,
        to: LocationId,
        departed_at: GameTime,
    },
    /// 지도 위 임의 지점에 서 있다 (지점 이동이 끝났거나, 지점 이동 중 취소·조우로 멈췄다).
    /// JSON: `{"type":"at_point","point":{"x":..,"y":..}}`.
    AtPoint { point: MapPoint },
    /// 서버가 길찾기로 계산한 꺾은선 경로를 따라 `to` 지점으로 이동 중. 경로 자체는 스냅샷의
    /// `movement.path` 가 가진다. JSON: `{"type":"on_path","departed_at":..,"to":{"x":..,"y":..}}`.
    OnPath { departed_at: GameTime, to: MapPoint },
    /// 이동을 취소해 경로 위에서 멈춰 있다. `from` 에서 `to` 쪽으로 `traveled_seconds` 만큼
    /// 갔다. 다시 움직이면 `from`/`to` 어느 끝으로도 갈 수 있다.
    StoppedOnRoute {
        route: RouteId,
        from: LocationId,
        to: LocationId,
        traveled_seconds: u64,
    },
}
