//! 특수 행동 후보 생성과 만료 (design/29 3.1, D-099): 흔적 지점에 0.5 km 안으로 닿음, 숨은 장소 입구 도착을
//! 서버가 `special_actions` 로 표시한다. 새 행동 ID 는 없다 — 기존 행동(`investigate_sign`·`enter_dungeon`)에 붙는
//! 상황 표지이고, 항목의 `action_id` 는 항상 `available_actions` 에 있다(없으면 내리지 않는다).
//! PHASE 3 NPC 대화(SRV-70, #126)는 `candidates` 에 `kind: npc` 후보를 이어 붙이면 된다 (AI 제안은 서버 허용 후보와
//! 대조한 뒤에만).

use living_world_domain::character::SpecialOffer;
use living_world_domain::map::MapPoint;
use living_world_domain::time::{GameTime, SECONDS_PER_MINUTE};
use living_world_domain::world::TRAIL_WAYPOINTS;
use living_world_protocol::{ActionId, EventBody, SpecialAction, SpecialActionKind};
use living_world_rules::perception::trail_sign_label;
use living_world_rules::trail::{INVESTIGATE_MINUTES, INVESTIGATE_RANGE_KM, clues_needed};

use super::investigate::{TRACKING, check_chain, mastery};
use super::{dungeon, nearby, view};
use crate::world::types::WorldState;

/// 알린 항목이 유효한 게임 시간 (분, D-099: 알린 시각 + 2시간).
const OFFER_LIFETIME_MINUTES: u64 = 120;

/// 후보 하나: 만료 시각은 알린 기록이 정한다.
struct Candidate {
    action: SpecialAction,
    /// 장소에 묶인 상시 행동이라 알림(`special_action_offered`)과 만료 기록을 남기지 않는다 (훈련장).
    standing: bool,
}

/// 스냅샷 `special_actions`: 알린 기록이 만료되지 않은 후보 (아직 알리지 않은 후보는 만료를 지금 + 2시간으로 본다).
pub(super) fn view(state: &WorldState, now: GameTime) -> Vec<SpecialAction> {
    let default_expiry = GameTime(now.0 + OFFER_LIFETIME_MINUTES * SECONDS_PER_MINUTE);
    candidates(state, now)
        .into_iter()
        .filter_map(|candidate| {
            if candidate.standing {
                return Some(candidate.action);
            }
            let mut action = candidate.action;
            let expiry = state
                .character
                .special_offers
                .iter()
                .find(|offer| offer.id == action.id)
                .map_or(default_expiry, |offer| offer.expires_at);
            (now < expiry).then(|| {
                action.expires_at_seconds = Some(expiry);
                action
            })
        })
        .collect()
}

/// 새 후보를 알리고(`special_action_offered`, 항목마다 한 번) 사라진 후보의 기록을 지운다.
/// 만료된 기록도 지우므로, 조건이 그대로인 후보는 만료마다 한 번 다시 알린다 (만료 전에는 중복 없음).
/// 만기 작업을 처리한 직후 불린다: 도착·정지·시간 경과로 후보가 달라진다.
pub(super) fn refresh(state: &mut WorldState, now: GameTime) {
    let found: Vec<Candidate> = candidates(state, now)
        .into_iter()
        .filter(|candidate| !candidate.standing)
        .collect();
    state
        .character
        .special_offers
        .retain(|offer| now < offer.expires_at && found.iter().any(|c| c.action.id == offer.id));
    for candidate in found {
        if state
            .character
            .special_offers
            .iter()
            .any(|offer| offer.id == candidate.action.id)
        {
            continue;
        }
        let expires_at = GameTime(now.0 + OFFER_LIFETIME_MINUTES * SECONDS_PER_MINUTE);
        state.character.special_offers.push(SpecialOffer {
            id: candidate.action.id.clone(),
            expires_at,
        });
        let mut action = candidate.action;
        action.expires_at_seconds = Some(expires_at);
        let text = format!("무언가 눈에 띈다: {}", action.label);
        state.append_event(text, EventBody::SpecialActionOffered { action });
    }
}

/// 지금 후보 전부 (만료는 보지 않는다). 항목의 행동이 `available_actions` 에 없으면 뺀다.
fn candidates(state: &WorldState, now: GameTime) -> Vec<Candidate> {
    let available = view::available_ids(state, now);
    let mut found = Vec::new();
    if available.contains(&ActionId::InvestigateSign) {
        found.extend(trail_points(state, now));
    }
    if available.contains(&ActionId::EnterDungeon) {
        found.extend(entrances(state, now));
    }
    found.extend(training_ground(&available));
    found
}

/// 체인 다음 지점에 0.5 km 안으로 닿았다. 첫 지점 후보는 색인의 칸, 이어지는 지점은 진행 중인 체인만 본다
/// (전체 흔적을 훑지 않는다). 게이지 6 으로 드러난 첫 지점은 `hidden`, 그 밖은 `discovery`.
fn trail_points(state: &WorldState, now: GameTime) -> Vec<Candidate> {
    let Some(position) = nearby::character_point(state, now) else {
        return Vec::new();
    };
    let tracking = mastery(state, TRACKING);
    let mut numbers = state
        .catalog
        .trail_index
        .near(position, INVESTIGATE_RANGE_KM);
    for progress in &state.character.trail_progress {
        if let Some(number) = state
            .catalog
            .trails
            .iter()
            .position(|trail| trail.id == progress.trail)
        {
            numbers.push(number);
        }
    }
    numbers.sort_unstable();
    numbers.dedup();
    numbers
        .into_iter()
        .filter_map(|number| {
            let trail = state.catalog.trails.get(number)?;
            let clues = state
                .character
                .trail_progress
                .iter()
                .find(|p| p.trail == trail.id)
                .map_or(0, |p| p.clues);
            let index = clues as usize;
            if clues >= clues_needed(tracking) || index >= TRAIL_WAYPOINTS {
                return None;
            }
            let exposed = state.character.exploration.is_exposed(&trail.id);
            if clues == 0 && !exposed {
                return None;
            }
            let point: MapPoint = trail.waypoints.get(index).copied()?;
            if point.distance(position) > INVESTIGATE_RANGE_KM {
                return None;
            }
            check_chain(state, now, &trail.id, index, tracking).ok()?;
            let target = nearby::trail_ref(&trail.id, index).0;
            Some(Candidate {
                action: SpecialAction {
                    id: format!("sa_investigate_sign_{target}"),
                    kind: if clues == 0 && exposed {
                        SpecialActionKind::Hidden
                    } else {
                        SpecialActionKind::Discovery
                    },
                    label: format!("{}을 따라 조사한다", trail_sign_label(index)),
                    hint: Some(format!("게임 {INVESTIGATE_MINUTES}분")),
                    action_id: ActionId::InvestigateSign,
                    target_id: Some(target),
                    expires_at_seconds: None,
                },
                standing: false,
            })
        })
        .collect()
}

/// 발견한 숨은 장소의 입구에 도착했다.
fn entrances(state: &WorldState, now: GameTime) -> Vec<Candidate> {
    dungeon::entrances(state, now)
        .into_iter()
        .map(|entrance| Candidate {
            action: SpecialAction {
                id: format!("sa_enter_dungeon_{}", entrance.dungeon_id.0),
                kind: SpecialActionKind::Discovery,
                label: format!("{} 입구로 들어간다", entrance.name),
                hint: Some(format!("권장 레벨 {}", entrance.recommended_level)),
                action_id: ActionId::EnterDungeon,
                target_id: Some(entrance.dungeon_id.0),
                expires_at_seconds: None,
            },
            standing: false,
        })
        .collect()
}

/// 훈련장 지점에 있을 때만 내려가는 표지 (D-160, design/29 2.8): 허수아비 공격과 자동 수련 켜기·멈추기.
/// 후보는 `available_actions` 가 정하므로 지점을 떠나거나 전투·이동이 시작되면 저절로 사라진다. 진행·횟수는 싣지 않는다.
fn training_ground(available: &[ActionId]) -> Vec<Candidate> {
    let auto_running = available.contains(&ActionId::StopTraining);
    [
        (ActionId::TrainDummy, "sa_train_dummy", "허수아비 공격"),
        (ActionId::StartTraining, "sa_start_training", "자동 수련"),
        (ActionId::StopTraining, "sa_stop_training", "수련 멈춤"),
    ]
    .into_iter()
    .filter(|(action_id, _, _)| {
        // 자동 수련 중에는 직접 치기가 거절되므로 표지도 내리지 않는다.
        available.contains(action_id) && !(*action_id == ActionId::TrainDummy && auto_running)
    })
    .map(|(action_id, id, label)| Candidate {
        action: SpecialAction {
            id: id.to_owned(),
            kind: SpecialActionKind::Training,
            label: label.to_owned(),
            hint: None,
            action_id,
            target_id: None,
            expires_at_seconds: None,
        },
        standing: true,
    })
    .collect()
}
