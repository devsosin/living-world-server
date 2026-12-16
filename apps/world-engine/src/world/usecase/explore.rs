//! 자동 발견 처리 (design/29 6.4~6.6, D-073 C·D-097): 게임 10분 틱마다 캐릭터의 체인별 탐색 게이지를 올리고,
//! 닿은 단계의 결과(`exploration_hint` 이벤트, 흔적 노출)를 남긴다. 행동이 아니라 시간 진행이다.
//! 틱 비용은 캐릭터당 상수다 (체인 색인에서 반경 안 칸만 본다).

use living_world_domain::map::{Bearing, MapPoint, Terrain};
use living_world_domain::time::{GameTime, SECONDS_PER_MINUTE};
use living_world_protocol::{
    EventBody, ExplorationHint, ExplorationView, Narration, NarrationTrigger,
};
use living_world_rules::encounter::depth_at;
use living_world_rules::movement::MovementMode;
use living_world_rules::perception::effective_radius_km;
use living_world_rules::trail::{
    Activity, EXPLORE_TICK_MINUTES, ExploreStep, TickInput, current_hint, explore_tick,
    trace_radius_km,
};

use super::emit::emit;
use super::investigate::{SCOUTING, TRACKING, mastery};
use super::{dungeon, nearby, trail_text};
use crate::world::scheduler::JobKind;
use crate::world::types::WorldState;

/// 탐색 틱 작업 처리. 한 주기 넘게 밀려 처리되면(재시작 따라잡기·오프라인) 게이지를 올리지 않고
/// 현재 뒤 첫 시점으로 다시 예약한다 (접속해 있는 게임 시간만 쌓인다).
pub(super) fn tick(state: &mut WorldState, due: GameTime, now: GameTime) {
    let interval = EXPLORE_TICK_MINUTES * SECONDS_PER_MINUTE;
    let late = now.0.saturating_sub(due.0);
    let next = if late > interval {
        GameTime(due.0 + (late / interval + 1) * interval)
    } else {
        accrue(state, due);
        GameTime(due.0 + interval)
    };
    state.jobs.schedule(next, JobKind::ExplorationTick);
}

/// 스냅샷 `exploration`: 지금 유효한 힌트 (없으면 `None`). 게이지 값은 내리지 않는다.
pub(super) fn view(state: &WorldState, now: GameTime) -> Option<ExplorationView> {
    if state.character.exploration.is_empty() {
        return None;
    }
    let position = nearby::character_point(state, now)?;
    let radius = radius_at(state, now, position);
    let (step, bearing) = current_hint(
        &state.character.exploration,
        &state.catalog.trails,
        &state.catalog.trail_index,
        &state.character.trail_progress,
        position,
        radius,
        mastery(state, TRACKING),
    )?;
    Some(ExplorationView {
        hint: Some(ExplorationHint { step, bearing }),
    })
}

/// 틱 하나를 `at` 시점의 상태로 적용한다.
fn accrue(state: &mut WorldState, at: GameTime) {
    let Some(position) = nearby::character_point(state, at) else {
        return;
    };
    let terrain = state
        .map
        .terrain
        .terrain_at(position)
        .unwrap_or(Terrain::Plain);
    let input = TickInput {
        activity: activity(state, at),
        depth: depth_at(&state.map, position),
        scouting: mastery(state, SCOUTING),
        tracking: mastery(state, TRACKING),
        position,
        base_radius_km: effective_radius_km(terrain, at),
    };
    let events = explore_tick(
        &mut state.character.exploration,
        &state.catalog.trails,
        &state.catalog.trail_index,
        &state.character.trail_progress,
        &input,
    );
    for event in events {
        match event.step {
            ExploreStep::Vague => hint(state, 1, None, trail_text::exploration_vague()),
            ExploreStep::Bearing(bearing) => hint(
                state,
                2,
                Some(bearing),
                trail_text::exploration_bearing(bearing),
            ),
            ExploreStep::Exposed => exposed(state),
        }
    }
}

/// 틱 사이에 하던 일 (달리기·전투·던전은 게이지를 올리지 않는다).
fn activity(state: &WorldState, at: GameTime) -> Activity {
    if state.battle.is_some() || state.engaging {
        Activity::Battle
    } else if dungeon::in_run(state) {
        Activity::Dungeon
    } else if let Some(travel) = &state.travel {
        match travel.mode_at(at) {
            MovementMode::Run => Activity::Running,
            MovementMode::Walk => Activity::Walking,
        }
    } else if state.rest.is_some() {
        Activity::Resting
    } else {
        Activity::Standing
    }
}

fn radius_at(state: &WorldState, now: GameTime, position: MapPoint) -> f64 {
    let terrain = state
        .map
        .terrain
        .terrain_at(position)
        .unwrap_or(Terrain::Plain);
    trace_radius_km(
        effective_radius_km(terrain, now),
        depth_at(&state.map, position),
        mastery(state, SCOUTING),
    )
}

/// 게이지 2·4: 힌트 이벤트 (서술이라 `state_version` 은 오르지 않는다).
fn hint(state: &mut WorldState, step: u8, bearing: Option<Bearing>, text: String) {
    state.append_event(
        text.clone(),
        EventBody::ExplorationHint {
            step,
            bearing,
            text,
        },
    );
}

/// 게이지 6: 로그 한 줄을 남기고 주변을 즉시 갱신한다 (새 `sign` 항목이 `nearby_updated` 로 나간다).
fn exposed(state: &mut WorldState) {
    let text = trail_text::exploration_exposed();
    let narration = Narration {
        trigger: NarrationTrigger::SignAhead,
        terrain: None,
        location_id: None,
        remaining_km: None,
        variant: Some("discovered".to_owned()),
        text: text.clone(),
    };
    emit(state, text, EventBody::Narration(narration));
    nearby::request(state, true);
}
