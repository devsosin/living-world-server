//! 이동 가능 여부 판정과 계획 생성: 인접 장소(노선)와 지도 위 지점(길찾기) 둘 다 `Travel` 을 만든다.

use living_world_domain::character::Character;
use living_world_domain::ids::{LocationId, RouteId};
use living_world_domain::map::{GameMap, MapPoint};
use living_world_domain::time::{GameTime, Position};

use super::cancel::cancel;
use super::errors::MoveError;
use super::locate::resting_point;
use super::pathing::{MovementMode, PathError, find_path, route_path};
use super::resume::{Stop, resume_plan};
use super::travel::{Travel, TravelKind};
use crate::stamina::run_drain_percent;
use crate::state::Engagement;

/// 인접한 장소로 가는 이동 계획을 만든다 (목적지 = 노드). 경로 위 정지 지점에서는 그 경로의
/// 양 끝 노드로만 갈 수 있다. 거리·시간은 양 끝 장소 좌표에서 파생한다.
///
/// # Errors
/// 전투 중·이동 중·같은 장소·비인접·차단 경로·지도에 없는 장소면 `MoveError`.
pub fn plan_move(
    map: &GameMap,
    character: &Character,
    engagement: Engagement,
    target: &LocationId,
    now: GameTime,
) -> Result<Travel, MoveError> {
    if engagement == Engagement::InCombat {
        return Err(MoveError::InCombat);
    }
    let from = match &character.position {
        Position::OnRoute { .. } | Position::OnPath { .. } => return Err(MoveError::AlreadyMoving),
        Position::AtPoint { .. } => return Err(MoveError::NotAtNode),
        Position::StoppedOnRoute { .. } => {
            return resume_from_stop(map, character, target, now);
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
    route_travel(map, &route.id, from, now, character)
}

/// 지도 위 지점으로 가는 이동 계획을 만든다: 현재 위치(노드·지점·경로 위 정지)에서 길찾기로 꺾은선
/// 경로를 계산한다. 클라이언트가 경로를 정하지 않는다. 미리보기(읽기 전용 조회)도 같은 함수를 쓴다.
///
/// # Errors
/// 전투 중·이동 중이면 `InCombat`/`AlreadyMoving`, 범위 밖이면 `OutOfBounds`, 서 있을 수 없는 곳이거나
/// 길이 없으면 `Unreachable`, 이미 그 자리면 `AlreadyThere`.
pub fn plan_free_move(
    map: &GameMap,
    character: &Character,
    engagement: Engagement,
    target: MapPoint,
    mode: MovementMode,
    now: GameTime,
) -> Result<Travel, MoveError> {
    if engagement == Engagement::InCombat {
        return Err(MoveError::InCombat);
    }
    if matches!(
        character.position,
        Position::OnRoute { .. } | Position::OnPath { .. }
    ) {
        return Err(MoveError::AlreadyMoving);
    }
    let start = resting_point(map, &character.position).ok_or(MoveError::InconsistentPosition)?;
    let path = find_path(map, mode, start, target).map_err(|error| match error {
        PathError::OutOfBounds(_) => MoveError::OutOfBounds,
        PathError::Impassable(_) | PathError::Unreachable => MoveError::Unreachable,
    })?;
    if path.total_seconds() == 0 {
        return Err(MoveError::AlreadyThere);
    }
    Ok(Travel {
        kind: TravelKind::Free,
        path,
        departed_at: now,
        mode_changes: Vec::new(),
        start_stamina: Some(character.stamina_or_full()),
        run_drain_percent: run_drain_percent(character),
    }
    .with_exhaustion_planned())
}

/// 이동 중에 새 지점으로 다시 가는 계획: 지금(`now`) 보간 지점에서 정지 상태와 같은 규칙으로 길찾기한다.
/// `character` 의 스태미나는 `now` 의 값이어야 한다. 기존 이동의 교체는 호출자가 같은 행동에서 한다.
///
/// # Errors
/// `plan_free_move` 와 같고, 이미 도착 시각이 지났으면 `AlreadyArrived`.
pub fn plan_redirect(
    map: &GameMap,
    character: &Character,
    current: &Travel,
    engagement: Engagement,
    target: MapPoint,
    mode: MovementMode,
    now: GameTime,
) -> Result<Travel, MoveError> {
    let here = cancel(current, now)?.point;
    let mut standing = character.clone();
    standing.position = Position::AtPoint { point: here };
    plan_free_move(map, &standing, engagement, target, mode, now)
}

/// `route` 위를 `from` 에서 반대편으로 가는 이동 (`departed_at` 출발).
pub(super) fn route_travel(
    map: &GameMap,
    route_id: &RouteId,
    from: &LocationId,
    departed_at: GameTime,
    character: &Character,
) -> Result<Travel, MoveError> {
    let route = map.route(route_id).ok_or(MoveError::InconsistentPosition)?;
    let to = route
        .other_end(from)
        .ok_or(MoveError::InconsistentPosition)?
        .clone();
    let path =
        route_path(map, MovementMode::Walk, route, from).ok_or(MoveError::InconsistentPosition)?;
    Ok(Travel {
        kind: TravelKind::Route {
            route: route.id.clone(),
            from: from.clone(),
            to,
        },
        path,
        departed_at,
        mode_changes: Vec::new(),
        start_stamina: Some(character.stamina_or_full()),
        run_drain_percent: run_drain_percent(character),
    })
}

/// 정지 지점에서 `target`(경로 양 끝 중 하나)으로 다시 가는 계획.
fn resume_from_stop(
    map: &GameMap,
    character: &Character,
    target: &LocationId,
    now: GameTime,
) -> Result<Travel, MoveError> {
    let stop = Stop::of(&character.position).ok_or(MoveError::InconsistentPosition)?;
    if map.location(target).is_none() {
        return Err(MoveError::UnknownLocation(target.clone()));
    }
    resume_plan(map, &stop, target, now, character)
}
