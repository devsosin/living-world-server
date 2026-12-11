//! 캐릭터·부대의 위치 (노드 위 / 경로 위 진행).

use serde::{Deserialize, Serialize};

use super::game_time::GameTime;
use crate::ids::{LocationId, RouteId};

/// 캐릭터·부대의 위치: 노드 위, 또는 경로(간선) 위의 진행 지점.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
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
}
