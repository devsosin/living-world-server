//! 흔적 조사 (design/22, D-031): `investigate_sign`, 스냅샷 `places.trails`.
//! 대상은 주변 목록의 흔적이다: 체인 지점(`tr_<체인>_<번호>`)은 0.5 km 안에서 차례대로, 일반 짐승의 흔적
//! (`rm_<번호>`)은 단서 없이 서술만 남는다. 조사가 끝나면 정찰 스킬을 반영한다 (첫 조사는 발견, 체인 단서는 숙련).

use living_world_domain::ids::{SkillId, TrailId};
use living_world_domain::map::MapPoint;
use living_world_domain::time::{GameTime, SECONDS_PER_MINUTE};
use living_world_protocol::{
    ActionAccepted, ActionId, ActionJobId, ActionRequest, ErrorCode, EventBody, Narration,
    NarrationTrigger, PlacesView, TrailHint, TrailId as WireTrailId, TrailView,
};
use living_world_rules::perception::{SightKind, Sighting, Subject};
use living_world_rules::skill::SkillEvent;
use living_world_rules::trail::{
    INVESTIGATE_MINUTES, INVESTIGATE_RANGE_KM, InvestigateError, check_investigate, clues_needed,
    next_hint, record_clue,
};

use super::change::Rejection;
use super::emit::emit;
use super::{nearby, recovery, skills, trail_text, view};
use crate::clock::ClockReading;
use crate::world::types::WorldState;

/// 정찰·추적 스킬 ID.
pub(super) const SCOUTING: &str = "scouting";
pub(super) const TRACKING: &str = "tracking";

/// 이 모듈이 처리하는 행동인가.
pub(super) fn handles(action: ActionId) -> bool {
    action == ActionId::InvestigateSign
}

/// 지금 조사할 수 있는 흔적이 있는가 (이동·휴식·조사 중이 아니고, 일반 흔적이 보이거나 체인 지점에 닿았을 때).
pub(super) fn available(state: &WorldState, now: GameTime) -> bool {
    blocked(state, now).is_none()
        && nearby::perceive_at(state, now).is_some_and(|perception| {
            perception
                .sightings
                .iter()
                .any(|sighting| investigable(state, now, sighting))
        })
}

/// 조사를 시작하고 응답을 만든다. 거절이면 상태는 그대로다.
pub(super) fn apply(
    state: &mut WorldState,
    now: ClockReading,
    request: &ActionRequest,
) -> Result<ActionAccepted, Rejection> {
    if let Some(reason) = blocked(state, now.game_time) {
        return Err(Rejection::new(ErrorCode::InvalidAction, reason));
    }
    let sighting = find_sighting(state, now.game_time, request)?;
    let tracking = mastery(state, TRACKING);
    match &sighting.subject {
        Subject::Trail { trail, index } => {
            clue(state, now.game_time, trail, *index, &sighting, tracking)?;
        }
        Subject::Roamer(_) => plain(state, &sighting),
        Subject::Landmark(_) => {
            return Err(Rejection::new(
                ErrorCode::NothingToInvestigate,
                "조사할 수 있는 흔적이 아니다",
            ));
        }
    }
    let end = GameTime(now.game_time.0 + INVESTIGATE_MINUTES * SECONDS_PER_MINUTE);
    state.investigating_until = Some(end);
    state.last_job += 1;
    Ok(ActionAccepted {
        action_job_id: ActionJobId(format!("job_{}", state.last_job)),
        game_start_seconds: Some(now.game_time),
        game_end_seconds: Some(end),
        real_duration_seconds: (end.seconds_since(now.game_time) as f64 / now.time_scale).ceil()
            as u64,
        state_version: state.state_version,
        available_actions: view::available_ids(state, now.game_time),
    })
}

/// 스냅샷 `places`: 진행 중인 체인(단서가 있고 아직 끝나지 않은 것)과 다음 지점 힌트. 없으면 `None`.
pub(super) fn places_view(state: &WorldState, now: GameTime) -> Option<PlacesView> {
    let tracking = mastery(state, TRACKING);
    let from = nearby::character_point(state, now);
    let trails: Vec<TrailView> = state
        .character
        .trail_progress
        .iter()
        .filter(|progress| progress.clues < clues_needed(tracking))
        .filter_map(|progress| {
            let trail = state
                .catalog
                .trails
                .iter()
                .find(|t| t.id == progress.trail)?;
            let hint = from
                .zip(trail.waypoints.get(progress.clues as usize))
                .map(|(from, next)| hint_of(from, *next, tracking));
            Some(TrailView {
                trail_id: WireTrailId::new(progress.trail.0.clone()),
                clues: progress.clues,
                needed: clues_needed(tracking),
                hint,
            })
        })
        .collect();
    (!trails.is_empty()).then(|| PlacesView {
        discovered_places: Vec::new(),
        trails,
    })
}

/// 지금 조사를 시작할 수 없는 이유 (없으면 `None`).
fn blocked(state: &WorldState, now: GameTime) -> Option<&'static str> {
    if state.travel.is_some() {
        Some("이동 중에는 흔적을 조사할 수 없다")
    } else if state.rest.is_some() {
        Some("쉬는 동안에는 흔적을 조사할 수 없다")
    } else if state.investigating_until.is_some_and(|until| now < until) {
        Some("흔적을 살피는 중이다")
    } else {
        None
    }
}

/// 이 항목을 지금 조사할 수 있는가 (일반 흔적은 보이면 되고, 체인 지점은 차례·거리·간격을 본다).
fn investigable(state: &WorldState, now: GameTime, sighting: &Sighting) -> bool {
    match &sighting.subject {
        Subject::Roamer(_) => sighting.kind == SightKind::Sign,
        Subject::Trail { trail, index } => {
            check_chain(state, now, trail, *index, mastery(state, TRACKING)).is_ok()
        }
        Subject::Landmark(_) => false,
    }
}

/// 요청의 `target_id` 가 가리키는, 지금 보이는 흔적.
fn find_sighting(
    state: &WorldState,
    now: GameTime,
    request: &ActionRequest,
) -> Result<Sighting, Rejection> {
    let missing = || Rejection::new(ErrorCode::NothingToInvestigate, "보이지 않는 흔적이다");
    let id = request.target_id.as_deref().ok_or_else(|| {
        Rejection::new(ErrorCode::InvalidAction, "target_id(주변 흔적)가 필요하다")
    })?;
    let perception = nearby::perceive_at(state, now).ok_or_else(missing)?;
    perception
        .sightings
        .into_iter()
        .find(|sighting| {
            nearby::entry_id(&sighting.subject).0 == id && matches!(sighting.kind, SightKind::Sign)
        })
        .ok_or_else(missing)
}

/// 체인 지점 조사 조건 (규칙 `check_investigate` 를 현재 위치·진행으로 부른다).
fn check_chain(
    state: &WorldState,
    now: GameTime,
    trail: &TrailId,
    index: usize,
    tracking: Option<u32>,
) -> Result<(), InvestigateError> {
    let Some(def) = state.catalog.trails.iter().find(|t| &t.id == trail) else {
        return Err(InvestigateError::NotNext);
    };
    let at = nearby::character_point(state, now).unwrap_or(MapPoint { x: -1e9, y: -1e9 });
    let progress = state
        .character
        .trail_progress
        .iter()
        .find(|p| &p.trail == trail);
    check_investigate(def, progress, index, at, now, tracking)
}

/// 체인 단서 하나: 조건 확인 → 단서 기록 → `trail_progressed` → 스킬(첫 조사 발견, 정찰 숙련).
fn clue(
    state: &mut WorldState,
    now: GameTime,
    trail: &TrailId,
    index: usize,
    sighting: &Sighting,
    tracking: Option<u32>,
) -> Result<(), Rejection> {
    check_chain(state, now, trail, index, tracking).map_err(|error| match error {
        InvestigateError::TooSoon { .. } => {
            Rejection::new(ErrorCode::InvalidAction, error.to_string())
        }
        InvestigateError::TooFar => Rejection::new(
            ErrorCode::NothingToInvestigate,
            format!("{} ({INVESTIGATE_RANGE_KM}km 안으로 다가가야 한다)", error),
        ),
        _ => Rejection::new(ErrorCode::NothingToInvestigate, error.to_string()),
    })?;
    recovery::commit(state, now);
    let clues = record_clue(&mut state.character.trail_progress, trail, now);
    let needed = clues_needed(tracking);
    let hint = (clues < needed)
        .then(|| {
            let next = state
                .catalog
                .trails
                .iter()
                .find(|t| &t.id == trail)?
                .waypoints
                .get(clues as usize)
                .copied()?;
            Some(hint_of(
                nearby::character_point(state, now)?,
                next,
                tracking,
            ))
        })
        .flatten();
    emit(
        state,
        trail_text::clue_found(
            &sighting.label,
            clues,
            needed,
            hint.map(|h| (h.bearing, h.distance_km)),
        ),
        EventBody::TrailProgressed {
            trail_id: WireTrailId::new(trail.0.clone()),
            clues,
            needed,
            hint,
        },
    );
    skills::on_event(state, SkillEvent::SignInvestigated);
    skills::train(state, SCOUTING, 1);
    Ok(())
}

/// 체인에 속하지 않는 흔적: 서술만 남는다 (단서·숙련 카운터 없음). 첫 조사는 정찰을 깨닫게 한다.
fn plain(state: &mut WorldState, sighting: &Sighting) {
    let text = trail_text::plain_sign(&sighting.label);
    let narration = Narration {
        trigger: NarrationTrigger::SignAhead,
        terrain: None,
        location_id: None,
        remaining_km: None,
        variant: Some("investigated".to_owned()),
        text: text.clone(),
    };
    state
        .events
        .append(state.state_version, text, EventBody::Narration(narration));
    skills::on_event(state, SkillEvent::SignInvestigated);
}

fn hint_of(from: MapPoint, next: MapPoint, tracking: Option<u32>) -> TrailHint {
    let (bearing, distance_km) = next_hint(from, next, tracking);
    TrailHint {
        bearing,
        distance_km,
    }
}

/// 발견한 스킬의 숙련 단계.
pub(super) fn mastery(state: &WorldState, skill: &str) -> Option<u32> {
    state.character.mastery_of(&SkillId::new(skill))
}
