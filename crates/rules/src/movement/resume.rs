//! 경로 위 정지 지점에서 다시 움직이기: 경로의 양 끝 노드 어느 쪽으로도 갈 수 있다.
//!
//! 재이동은 새 표현을 만들지 않고 기존 `OnRoute` 로 환산한다. 출발 시각을 "지금 - 그 끝에서
//! 이미 간 초" 로 당겨 놓으면 (가상 출발) 진행률·도착 시각·보간이 이어지고 `current_move`
//! 가 그대로 복구한다.

use living_world_domain::character::Character;
use living_world_domain::ids::{LocationId, RouteId};
use living_world_domain::map::{GameMap, Route};
use living_world_domain::time::{GameTime, Position, SECONDS_PER_MINUTE};

use super::errors::MoveError;
use super::pathing::route_seconds;
use super::plan::route_travel;
use super::travel::Travel;

/// `Position::StoppedOnRoute` 의 필드를 빌린 보기.
#[derive(Debug, Clone, Copy)]
pub struct Stop<'a> {
    pub route: &'a RouteId,
    pub from: &'a LocationId,
    pub to: &'a LocationId,
    pub traveled_seconds: u64,
}

impl Stop<'_> {
    fn route<'m>(&self, map: &'m GameMap) -> Result<&'m Route, MoveError> {
        map.route(self.route)
            .filter(|route| route.other_end(self.from) == Some(self.to))
            .ok_or(MoveError::InconsistentPosition)
    }
}

impl<'a> Stop<'a> {
    /// 위치가 경로 위 정지 상태면 그 필드를 빌린다.
    pub fn of(position: &'a Position) -> Option<Stop<'a>> {
        match position {
            Position::StoppedOnRoute {
                route,
                from,
                to,
                traveled_seconds,
            } => Some(Stop {
                route,
                from,
                to,
                traveled_seconds: *traveled_seconds,
            }),
            _ => None,
        }
    }
}

/// 정지 지점 `traveled_seconds`(`from` → `to` 쪽)에서 `target` 끝으로 가는 계획.
///
/// # Errors
/// 경로·끝점이 지도와 안 맞거나 가상 출발 시각이 음수면 `InconsistentPosition`,
/// `target` 이 경로 끝이 아니면 `NotAdjacent`, 경로가 차단됐으면 `RouteBlocked`.
pub(super) fn resume_plan(
    map: &GameMap,
    stop: &Stop<'_>,
    target: &LocationId,
    now: GameTime,
    character: &Character,
) -> Result<Travel, MoveError> {
    let route = stop.route(map)?;
    if route.blocked {
        return Err(MoveError::RouteBlocked(route.id.clone()));
    }
    let total = route_seconds(map, route).ok_or(MoveError::InconsistentPosition)?;
    let traveled = stop.traveled_seconds.min(total);
    let (start, already) = if target == stop.to {
        (stop.from, traveled)
    } else if target == stop.from {
        (stop.to, total - traveled)
    } else {
        return Err(MoveError::NotAdjacent {
            from: stop.from.clone(),
            to: target.clone(),
        });
    };
    let departed_at = now
        .0
        .checked_sub(already)
        .map(GameTime)
        .ok_or(MoveError::InconsistentPosition)?;
    route_travel(map, &route.id, start, departed_at, character)
}

/// 정지 지점에서 갈 수 있는 끝과 남은 게임 분(올림): `to` 쪽, `from` 쪽 순서.
/// 경로가 차단됐거나 지도와 안 맞으면 빈 목록이다.
pub fn resume_options(map: &GameMap, stop: &Stop<'_>) -> Vec<(LocationId, u32)> {
    let Ok(route) = stop.route(map) else {
        return Vec::new();
    };
    if route.blocked {
        return Vec::new();
    }
    let Some(total) = route_seconds(map, route) else {
        return Vec::new();
    };
    let traveled = stop.traveled_seconds.min(total);
    [(stop.to, total - traveled), (stop.from, traveled)]
        .into_iter()
        .map(|(end, seconds)| (end.clone(), seconds.div_ceil(SECONDS_PER_MINUTE) as u32))
        .collect()
}
