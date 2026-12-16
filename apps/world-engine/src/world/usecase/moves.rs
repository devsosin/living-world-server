//! 이동 행동: `rules::movement` 로 검증해 적용할 변경을 만든다 (상태는 건드리지 않는다).
//! 노선 이동(`move    let mode = mode_of(request)?;to_location`)과 지점 이동(`move_to_point`)은 같은 `Travel` 을 낳는다.

use living_world_domain::ids::LocationId;
use living_world_domain::map::MapPoint;
use living_world_domain::time::GameTime;
use living_world_protocol::{ActionRequest, ErrorCode, EventBody, PathView};
use living_world_rules::movement::{self, MoveError, MovementMode, Travel, TravelKind};
use living_world_rules::perception::roamer_point;
use living_world_rules::state::Engagement;

use super::change::{Change, JobEffect, Rejection};
use super::{discover, nearby, stamina, text, view};
use crate::world::types::WorldState;

impl From<&MoveError> for Rejection {
    fn from(error: &MoveError) -> Rejection {
        Rejection::new(ErrorCode::from(error), error.to_string())
    }
}

/// `move_to_location`: 인접 장소로 출발한다. 도착 확정은 예약 작업(`settle`)이 한다.
pub(super) fn move_to(
    state: &WorldState,
    now: GameTime,
    request: &ActionRequest,
) -> Result<Change, Rejection> {
    let target = request
        .target_id
        .as_deref()
        .map(LocationId::new)
        .ok_or_else(|| Rejection::new(ErrorCode::InvalidAction, "target_id(장소)가 필요하다"))?;
    // 발견한 숨은 장소는 지도 그래프 밖이라 그 지점으로 길찾기해 간다 (미발견은 알 수 없는 장소로 거절).
    if let Some(point) = discover::discovered_point(state, &target) {
        return free_move(state, now, request, point);
    }
    // 이동 중이면 지금 보간 지점에서 그 장소 지점으로 길찾기해 간다 (노선 계획은 노드에서만 선다).
    if state.travel.is_some() {
        let place = state
            .map
            .location(&target)
            .ok_or_else(|| Rejection::from(&MoveError::UnknownLocation(target.clone())))?;
        return free_move(state, now, request, place.point);
    }
    let character = stamina::character_at(state, now);
    let travel = movement::plan_move(&state.map, &character, Engagement::Free, &target, now)
        .map_err(|error| Rejection::from(&error))?;
    // 노선은 걷기로 짠 경로다: 달리기는 출발 시각부터 켠다 (경로는 그대로이고 시간표만 바뀐다).
    let travel = match mode_of(request) {
        MovementMode::Run => travel
            .with_mode(now, MovementMode::Run)
            .map_err(|error| Rejection::from(&error))?,
        MovementMode::Walk => travel,
    };
    Ok(started(state, travel))
}

/// `move_to_point`: 서버가 길찾기로 꺾은선 경로를 계산해 출발한다 (클라이언트 경로는 받지 않는다).
pub(super) fn move_to_point(
    state: &WorldState,
    now: GameTime,
    request: &ActionRequest,
) -> Result<Change, Rejection> {
    let target = request
        .target
        .ok_or_else(|| Rejection::new(ErrorCode::InvalidAction, "target(좌표)이 필요하다"))?;
    free_move(state, now, request, target)
}

/// `approach_nearby`: 보이는 개체의 현재 위치로 길찾기해 이동을 시작한다. 접촉은 이동 중 판정이 확정한다.
/// 보이지 않거나 사라진 개체(장소·흔적 포함)는 `TARGET_NOT_FOUND`.
pub(super) fn approach(
    state: &WorldState,
    now: GameTime,
    request: &ActionRequest,
) -> Result<Change, Rejection> {
    let not_found = || Rejection::new(ErrorCode::TargetNotFound, "보이지 않거나 사라진 개체다");
    // 체인 흔적 지점: 개체가 아니라 고정 지점이라 그 자리로 곧장 걸어간다 (접촉 판정 없음).
    if let Some((trail, index)) = request
        .target_id
        .as_deref()
        .and_then(nearby::trail_from_ref)
    {
        let target =
            nearby::visible_trail_point(state, now, &trail, index).ok_or_else(not_found)?;
        return free_move(state, now, request, target);
    }
    let id = request
        .target_id
        .as_deref()
        .ok_or_else(|| Rejection::new(ErrorCode::InvalidAction, "target_id(주변 개체)가 필요하다"))
        .and_then(|id| nearby::roamer_from_ref(id).ok_or_else(not_found))?;
    if !nearby::approachable(state, now, id) {
        return Err(not_found());
    }
    let roamer = state.roamers.iter().find(|roamer| roamer.id == id);
    let target = roamer
        .and_then(|roamer| roamer_point(&state.map, roamer, state.world_seed, now))
        .ok_or_else(not_found)?;
    let travel = plan_free(state, now, request, target)?;
    let mut change = started(state, travel.clone());
    change.job = JobEffect::StartApproach(travel, id);
    Ok(change)
}

fn plan_free(
    state: &WorldState,
    now: GameTime,
    request: &ActionRequest,
    target: MapPoint,
) -> Result<Travel, Rejection> {
    let character = stamina::character_at(state, now);
    let mode = mode_of(request);
    match &state.travel {
        Some(current) => movement::plan_redirect(
            &state.map,
            &character,
            current,
            Engagement::Free,
            target,
            mode,
            now,
        ),
        None => {
            movement::plan_free_move(&state.map, &character, Engagement::Free, target, mode, now)
        }
    }
    .map_err(|error| Rejection::from(&error))
}

fn free_move(
    state: &WorldState,
    now: GameTime,
    request: &ActionRequest,
    target: MapPoint,
) -> Result<Change, Rejection> {
    Ok(started(state, plan_free(state, now, request, target)?))
}

/// 요청의 이동 수단 (생략하면 걷기).
fn mode_of(request: &ActionRequest) -> MovementMode {
    MovementMode::from(request.mode.unwrap_or_default())
}

/// 출발 변경: 새 위치, `move_started`, 이동 시간, 이동 시작 작업.
pub(super) fn started(state: &WorldState, travel: Travel) -> Change {
    let path = Some(PathView::from(&travel.path));
    // 이동 중에 받은 새 목적지: 같은 행동이 이전 이동을 교체한다 (취소 이벤트 없음).
    let redirected = state.travel.is_some();
    let (text, route, from, to) = match &travel.kind {
        TravelKind::Route { route, from, to } => (
            text::move_started(&view::place_name(state, from), &view::place_name(state, to)),
            Some(route.clone()),
            Some(from.clone()),
            Some(to.clone()),
        ),
        TravelKind::Free => {
            let target = travel.destination();
            (
                if redirected {
                    text::move_redirected(&view::point_phrase(state, target))
                } else {
                    text::point_move_started(&view::point_phrase(state, target))
                },
                None,
                None,
                None,
            )
        }
    };
    Change {
        position: travel.position(),
        body: EventBody::MoveStarted {
            route,
            from,
            to,
            path,
            started_at_seconds: travel.departed_at,
            arrives_at_seconds: travel.arrives_at(),
            resumed: false,
            redirected,
        },
        text,
        timing: Some((travel.departed_at, travel.arrives_at())),
        job: JobEffect::StartTravel(travel),
        roster: None,
        tactic: None,
        formation: None,
        after: Vec::new(),
    }
}

/// `cancel_move`: 지금 보간 지점에서 멈춘다 (노선이면 `StoppedOnRoute`, 지점 이동이면 `AtPoint`).
pub(super) fn cancel_move(state: &WorldState, now: GameTime) -> Result<Change, Rejection> {
    let travel = state
        .travel
        .as_ref()
        .ok_or_else(|| Rejection::from(&MoveError::NotMoving))?;
    let outcome = movement::cancel(travel, now).map_err(|error| Rejection::from(&error))?;
    let (text, body) = match &travel.kind {
        TravelKind::Route { from, to, .. } => (
            text::move_stopped(&view::place_name(state, from), &view::place_name(state, to)),
            EventBody::MoveCancelled {
                position: Some(outcome.position.clone()),
                point: None,
            },
        ),
        TravelKind::Free => (
            text::point_move_stopped(&view::point_phrase(state, outcome.point)),
            EventBody::MoveCancelled {
                position: None,
                point: Some(outcome.point),
            },
        ),
    };
    Ok(Change {
        position: outcome.position,
        body,
        text,
        timing: None,
        job: JobEffect::CancelArrival,
        roster: None,
        tactic: None,
        formation: None,
        after: Vec::new(),
    })
}
