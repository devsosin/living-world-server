//! 이동 가능 여부 판정과 계획 생성.

use living_world_domain::character::Character;
use living_world_domain::ids::{LocationId, RouteId};
use living_world_domain::map::GameMap;
use living_world_domain::time::{GameTime, Position};

use super::errors::MoveError;
use super::resume::{Stop, resume_plan};
use super::types::MovePlan;
use crate::state::Engagement;

/// 인접한 장소로 가는 이동 계획을 만든다 (목적지 = 노드). 경로 위 정지 지점에서는 그 경로의
/// 양 끝 노드로만 갈 수 있다.
///
/// # Errors
/// 전투 중·이동 중·같은 장소·비인접·차단 경로·지도에 없는 장소면 `MoveError`.
pub fn plan_move(
    map: &GameMap,
    character: &Character,
    engagement: Engagement,
    target: &LocationId,
    now: GameTime,
) -> Result<MovePlan, MoveError> {
    if engagement == Engagement::InCombat {
        return Err(MoveError::InCombat);
    }
    let from = match &character.position {
        Position::OnRoute { .. } => return Err(MoveError::AlreadyMoving),
        Position::StoppedOnRoute { .. } => {
            return resume_from_stop(map, &character.position, target, now);
        }
        Position::AtNode { location } => location,
    };
    if map.location(target).is_none() {
        return Err(MoveError::UnknownLocation(target.clone()));
    }
    if from == target {
        return Err(MoveError::SameLocation(from.clone()));
    }
    let route = map
        .neighbors(from)
        .find(|(_, end)| *end == target)
        .map(|(route, _)| route)
        .ok_or_else(|| MoveError::NotAdjacent {
            from: from.clone(),
            to: target.clone(),
        })?;
    if route.blocked {
        return Err(MoveError::RouteBlocked(route.id.clone()));
    }
    build_plan(map, &route.id, from, target, now)
}

/// 위치가 이동 중이면 그 계획을 지도에서 다시 만든다 (`Character.position` 만으로 복구).
///
/// # Errors
/// 이동 중이 아니면 `NotMoving`, 경로·끝점이 지도와 안 맞으면 `InconsistentPosition`.
pub fn current_move(map: &GameMap, position: &Position) -> Result<MovePlan, MoveError> {
    match position {
        Position::AtNode { .. } | Position::StoppedOnRoute { .. } => Err(MoveError::NotMoving),
        Position::OnRoute {
            route,
            from,
            to,
            departed_at,
        } => build_plan(map, route, from, to, *departed_at),
    }
}

pub(super) fn build_plan(
    map: &GameMap,
    route_id: &RouteId,
    from: &LocationId,
    to: &LocationId,
    departed_at: GameTime,
) -> Result<MovePlan, MoveError> {
    let route = map
        .route(route_id)
        .filter(|route| route.other_end(from) == Some(to))
        .ok_or(MoveError::InconsistentPosition)?;
    let start = map.location(from).ok_or(MoveError::InconsistentPosition)?;
    let end = map.location(to).ok_or(MoveError::InconsistentPosition)?;
    Ok(MovePlan {
        route: route.id.clone(),
        from: from.clone(),
        to: to.clone(),
        departed_at,
        arrives_at: departed_at.plus_minutes(u64::from(route.duration_minutes)),
        duration_minutes: route.duration_minutes,
        from_point: start.point,
        to_point: end.point,
        arrival_danger: end.danger,
        arrival_encounter_table: end.encounter_table.clone(),
    })
}

/// 정지 지점에서 `target`(경로 양 끝 중 하나)으로 다시 가는 계획.
fn resume_from_stop(
    map: &GameMap,
    position: &Position,
    target: &LocationId,
    now: GameTime,
) -> Result<MovePlan, MoveError> {
    let stop = Stop::of(position).ok_or(MoveError::InconsistentPosition)?;
    if map.location(target).is_none() {
        return Err(MoveError::UnknownLocation(target.clone()));
    }
    resume_plan(map, &stop, target, now)
}
