//! 상태를 응답 모양으로 읽는 도우미: 가능한 행동, 진행 중 이동.

use living_world_domain::ids::LocationId;
use living_world_domain::map::{Bearing, MapPoint};
use living_world_domain::time::GameTime;
use living_world_protocol::{ActionId, ModeSwitch, MoveMode, Movement, PathView};
use living_world_rules::actions::{ActionContext, ActionOption, ArmyOption, available_actions};
use living_world_rules::movement::TravelKind;
use living_world_rules::state::Engagement;

use super::upkeep::SECONDS_PER_DAY;
use super::{
    auto_train, bag, dialogue, dummy, dungeon, feed, growth, investigate, nearby, party, rest,
    resume, shop, stats, tavern, unit_jobs, unit_skill_order, unit_stats,
};
use crate::world::faction;
use crate::world::types::WorldState;

/// 이 거리(km) 안이면 "근처" 라고만 말한다.
const NEAR_KM: f64 = 1.0;

/// 이 엔진이 지금 처리하는 행동 중, 지금 요청할 수 있는 것 (중복 없이 후보 순서대로).
/// 조우 뒤 전투가 시작되기 전(`engaging`)과 전투 중에는 월드 행동을 모두 거절하므로 비워 둔다.
pub(super) fn available_ids(state: &WorldState, now: GameTime) -> Vec<ActionId> {
    if state.battle.is_some() || state.engaging {
        return Vec::new();
    }
    // 던전 런 중에는 던전 행동·가방·전술만 남는다 (월드 이동·휴식·거래·조사는 잠긴다).
    if dungeon::in_run(state) {
        let mut ids = dungeon::available(state, now);
        ids.extend(bag::available(state));
        ids.extend(stats::available(state));
        ids.extend(unit_skill_order::available(state));
        ids.push(ActionId::SetTactic);
        ids.push(ActionId::SetFormation);
        return ids;
    }
    let context = ActionContext {
        map: &state.map,
        character: &state.character,
        army: &state.army,
        pending: &state.pending,
        engagement: Engagement::Free,
        battle: None,
        now,
    };
    let mut ids = Vec::new();
    for option in available_actions(&context) {
        if let Some(id) = supported_id(&option)
            && !ids.contains(&id)
        {
            ids.push(id);
        }
    }
    // 지도 위로 걸어 나갈 수 있고 다가갈 개체가 보이면 접근할 수 있다.
    if ids.contains(&ActionId::MoveToPoint) && nearby::any_approachable(state, now) {
        ids.push(ActionId::ApproachNearby);
    }
    // 이동 중이면 수단(걷기·달리기)을 바꿀 수 있다.
    if ids.contains(&ActionId::CancelMove) {
        ids.push(ActionId::SetMoveMode);
    }
    // 사건 지역에 서 있고 그 사건이 보급·정찰을 받으면 개입할 수 있다.
    if faction::any_open(state, now) {
        ids.push(ActionId::ContributeEvent);
    }
    // 전투 뒤 멈춘 이동은 이어 갈 수 있다.
    if resume::available(state, now) {
        ids.push(ActionId::ResumeMove);
    }
    // 가만히 서 있고 회복할 것이 있으면 쉴 수 있다.
    if rest::available(state, now) {
        ids.push(ActionId::Rest);
    }
    // 가방·장비: 낄 장비·벗을 장비·쓸 소모품·버릴 아이템·가져올 보류 전리품이 있을 때.
    ids.extend(bag::available(state));
    // 스탯: 미배분 포인트가 있을 때.
    ids.extend(stats::available(state));
    // 부대 유닛 스탯: 배분할 수 있는 유닛이 있을 때 (던전 안에서는 잠긴다).
    ids.extend(unit_stats::available(state));
    // 유닛 스킬 순서: 직업이 있는 유닛이 있을 때 (전투 밖이면 언제나, 다음 전투부터 적용).
    ids.extend(unit_skill_order::available(state));
    // 부대 유닛 승급: 레벨·복무·희귀도 조건을 채운 유닛이 있을 때 (던전 안에서는 잠긴다).
    ids.extend(unit_jobs::available(state, now.0 / SECONDS_PER_DAY));
    // 던전: 발견한 입구에 서 있으면 입장할 수 있다.
    ids.extend(dungeon::available(state, now));
    // 상점: 상점이 있는 정착지에 정지해 있을 때만.
    ids.extend(shop::available(state));
    // 주점: 모집은 주점이 있는 정착지에서, 해고는 용병이 있으면 어디서나 (전투·던전 밖).
    ids.extend(tavern::available(state));
    // 흔적: 조사할 수 있는 흔적이 보일 때.
    if investigate::available(state, now) {
        ids.push(ActionId::InvestigateSign);
    }
    // 허수아비 훈련: 훈련장이 있는 정착지에 정지해 있을 때.
    ids.extend(dummy::available(state));
    ids.extend(auto_train::available(state));
    // 파티: 지금 파티 상태에서 의미 있는 행동.
    ids.extend(party::available(state));
    // 급식: 오늘 먹일 수 있는 포획 몬스터가 있고 식량이 있을 때.
    if feed::available(state, now) {
        ids.push(ActionId::FeedUnit);
    }
    // 시작 무기·직업 선택·전직: 후보가 있을 때만.
    ids.extend(growth::available(state));
    // NPC 대화: 말을 걸 NPC 가 있거나 대화가 열려 있을 때.
    ids.extend(dialogue::available(state));
    // 전술 프리셋은 전투 밖이면 언제나 바꿀 수 있다 (다음 전투부터 적용).
    ids.push(ActionId::SetTactic);
    // 진형도 전투 밖이면 언제나 바꿀 수 있다 (다음 전투부터 적용, design/28).
    ids.push(ActionId::SetFormation);
    ids
}

/// 후보 → 행동 ID. 열람·전투 입력은 이 경로가 받지 않으므로 `None`.
fn supported_id(option: &ActionOption) -> Option<ActionId> {
    match option {
        ActionOption::Move { .. } => Some(ActionId::MoveToLocation),
        ActionOption::MovePoint => Some(ActionId::MoveToPoint),
        ActionOption::CancelMove => Some(ActionId::CancelMove),
        ActionOption::Army(ArmyOption::EnlistPending { .. }) => Some(ActionId::EnlistUnit),
        ActionOption::Army(ArmyOption::ReleasePending { .. } | ArmyOption::ReleaseUnit { .. }) => {
            Some(ActionId::ReleaseUnit)
        }
        ActionOption::Army(ArmyOption::Replace { .. }) => Some(ActionId::ReplaceUnit),
        ActionOption::View(_) | ActionOption::Combat(_) => None,
    }
}

/// 이동 중이면 `now` 시점의 진행 지점을 담은 그 이동, 아니면 (정지 포함) `None`.
/// 경로(`path`)는 노선 이동에도 한 구간짜리로 싣고, 노선 이동은 `route`·`from`·`to` 도 채운다.
pub(super) fn movement_view(state: &WorldState, now: GameTime) -> Option<Movement> {
    let travel = state.travel.as_ref()?;
    let (route, from, to) = match &travel.kind {
        TravelKind::Route { route, from, to } => {
            (Some(route.clone()), Some(from.clone()), Some(to.clone()))
        }
        TravelKind::Free => (None, None, None),
    };
    Some(Movement {
        route,
        from,
        to,
        path: Some(PathView::from(&travel.path)),
        started_at_seconds: travel.departed_at,
        arrives_at_seconds: travel.arrives_at(),
        progress: travel.fraction(now),
        point: travel.sample(now).point,
        mode: MoveMode::from(travel.mode_at(now)),
        mode_switch: travel
            .next_mode_switch(now)
            .map(|(at_seconds, mode)| ModeSwitch {
                at_seconds,
                mode: MoveMode::from(mode),
            }),
    })
}

/// 장소 이름 (지도에 없으면 ID 그대로).
pub(super) fn place_name(state: &WorldState, id: &LocationId) -> String {
    state
        .map
        .location(id)
        .map_or_else(|| id.0.clone(), |location| location.name.clone())
}

/// 지도 위 지점을 말로 옮긴다: 가장 가까운 장소 이름 + 8방위 + 반올림한 km 거리.
/// 1 km 미만이면 "<장소> 근처", 장소가 없는 지도면 "지도 위 한 지점".
pub(super) fn point_phrase(state: &WorldState, point: MapPoint) -> String {
    let Some((place, distance)) = state.map.nearest_location(point) else {
        return "지도 위 한 지점".to_owned();
    };
    if distance < NEAR_KM {
        return format!("{} 근처", place.name);
    }
    let direction = Bearing::between(place.point, point).korean();
    format!("{} {direction}쪽 {}km 지점", place.name, distance.round())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::repository::builtin_state;

    #[test]
    fn a_point_is_phrased_relative_to_the_nearest_place_without_coordinates() {
        let state = builtin_state().unwrap();
        let place = state.map.locations[0].clone();
        let near = point_phrase(&state, place.point);
        assert_eq!(near, format!("{} 근처", place.name));
        let far = MapPoint {
            x: place.point.x + 5.0,
            y: place.point.y,
        };
        let text = point_phrase(&state, far);
        assert!(text.ends_with("km 지점"), "{text}");
        assert!(!text.contains('(') && !text.contains(','), "{text}");
    }
}
