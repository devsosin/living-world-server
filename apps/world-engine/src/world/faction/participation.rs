//! 플레이어 개입: 사건 지역에서 보급(식량 소비)·정찰(방문)·토벌(전투 승리)로 사건에 기여한다.
//! 위치 판정·후보는 엔진이 만든다. 기여 점수와 해결 판정은 `rules::events` 가 한다.

use living_world_domain::event::{ContributionKind, EventState, WorldEvent, template};
use living_world_domain::ids::{EventId, RegionId};
use living_world_domain::time::GameTime;
use living_world_protocol::EventBody;
use living_world_rules::events::{EventError, contribute};
use thiserror::Error;

use super::constants::{DEFAULT_SUPPLY_AMOUNT, MAX_SUPPLY_AMOUNT};
use super::lifecycle::close_if_due;
use super::text;
use super::view::summary;
use crate::world::types::WorldState;
use crate::world::usecase::character_point;
use crate::world::usecase::emit::emit;

/// 기여를 받아들일 수 없는 이유 (행동 응답의 오류 코드는 호출하는 쪽이 고른다).
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ContributeError {
    #[error("사건을 찾을 수 없다")]
    UnknownEvent,
    #[error("진행 중인 사건이 아니다")]
    NotActive,
    #[error("사건 지역({0})에 있어야 한다")]
    WrongPlace(String),
    #[error("식량이 모자란다 (필요 {need}, 보유 {have})")]
    NotEnoughFood { need: u32, have: u32 },
    #[error("한 번에 낼 수 있는 보급은 식량 {MAX_SUPPLY_AMOUNT} 까지다")]
    TooMuch,
    #[error("이 사건은 이미 정찰했다")]
    AlreadyScouted,
    #[error("이 사건은 그 기여를 받지 않는다")]
    NotAccepted,
}

/// 캐릭터가 지금 서 있는 지역 (이동 중이면 경로 위 지금 지점의 지역).
pub(in crate::world) fn player_region(state: &WorldState, now: GameTime) -> Option<RegionId> {
    let point = character_point(state, now)?;
    state.map.region_at(point).map(|region| region.id.clone())
}

/// 지금 개입할 수 있는 사건 후보: 같은 지역의 진행 중 사건 중 보급·정찰을 받는 것.
pub(in crate::world) fn any_open(state: &WorldState, now: GameTime) -> bool {
    let Some(region) = player_region(state, now) else {
        return false;
    };
    state.politics.events.iter().any(|event| {
        event.state == EventState::Active && event.region == region && interactive(event)
    })
}

/// 보급이나 정찰 중 하나라도 받는 사건인가.
fn interactive(event: &WorldEvent) -> bool {
    template(&event.template.0).is_some_and(|t| t.weights.supply > 0 || t.weights.scout > 0)
}

/// 행동(`contribute_event`)으로 기여한다: 검증 → 식량 차감 → 기여 기록 → `world_event_updated` → 종결 확인.
/// 실패하면 상태를 바꾸지 않는다.
///
/// # Errors
/// 모르는 사건, 활성 아님, 지역 밖, 식량 부족, 중복 정찰, 받지 않는 기여.
pub(in crate::world) fn contribute_event(
    state: &mut WorldState,
    now: GameTime,
    id: &EventId,
    kind: Option<ContributionKind>,
    amount: Option<u32>,
) -> Result<(), ContributeError> {
    let event = state
        .politics
        .event(id)
        .ok_or(ContributeError::UnknownEvent)?;
    if event.state != EventState::Active {
        return Err(ContributeError::NotActive);
    }
    let template = template(&event.template.0).ok_or(ContributeError::UnknownEvent)?;
    let region = event.region.clone();
    if player_region(state, now).as_ref() != Some(&region) {
        let name = state
            .map
            .regions
            .iter()
            .find(|r| r.id == region)
            .map_or_else(|| region.0.clone(), |r| r.name.clone());
        return Err(ContributeError::WrongPlace(name));
    }
    let who = state.character.id;
    let kind = kind.unwrap_or(if template.weights.supply > 0 {
        ContributionKind::Supply
    } else {
        ContributionKind::Scout
    });
    let amount = match kind {
        ContributionKind::Supply => amount.unwrap_or(DEFAULT_SUPPLY_AMOUNT),
        // 정찰은 방문 한 번이고 사건마다 한 번만 쓸 수 있다.
        ContributionKind::Scout => {
            if event
                .contributions
                .iter()
                .any(|c| c.contributor == who && c.kind == ContributionKind::Scout)
            {
                return Err(ContributeError::AlreadyScouted);
            }
            1
        }
        ContributionKind::Hunt => return Err(ContributeError::NotAccepted),
    };
    if kind == ContributionKind::Supply {
        if amount > MAX_SUPPLY_AMOUNT {
            return Err(ContributeError::TooMuch);
        }
        if state.character.food < amount {
            return Err(ContributeError::NotEnoughFood {
                need: amount,
                have: state.character.food,
            });
        }
    }
    // 규칙이 먼저 받아들여야 식량을 뺀다 (거절이면 아무것도 바뀌지 않는다).
    let Some(event) = state.politics.event_mut(id) else {
        return Err(ContributeError::UnknownEvent);
    };
    contribute(event, template, who, kind, amount, now).map_err(rule_error)?;
    if kind == ContributionKind::Supply {
        state.character.food -= amount;
    }
    announce(state, id, kind, amount);
    close_if_due(state, id, now);
    Ok(())
}

/// 전투 승리: 승리한 곳(캐릭터가 선 지역)의 진행 중 사건 중 토벌을 받는 것에 기여 한 번(전투 한 판 = 한 번).
pub(in crate::world) fn hunt(state: &mut WorldState, now: GameTime) {
    let Some(region) = player_region(state, now) else {
        return;
    };
    let targets: Vec<EventId> = state
        .politics
        .events
        .iter()
        .filter(|e| e.state == EventState::Active && e.region == region)
        .filter(|e| template(&e.template.0).is_some_and(|t| t.weights.hunt > 0))
        .map(|e| e.id.clone())
        .collect();
    let who = state.character.id;
    for id in targets {
        let Some(event) = state.politics.event_mut(&id) else {
            continue;
        };
        let Some(template) = template(&event.template.0) else {
            continue;
        };
        if contribute(event, template, who, ContributionKind::Hunt, 1, now).is_ok() {
            announce(state, &id, ContributionKind::Hunt, 1);
            close_if_due(state, &id, now);
        }
    }
}

fn announce(state: &mut WorldState, id: &EventId, kind: ContributionKind, amount: u32) {
    let Some(event) = state.politics.event(id).cloned() else {
        return;
    };
    let names = text::Names {
        regions: &state.map.regions,
        factions: &state.politics.factions,
    };
    let line = text::contributed(names, &event, kind, amount);
    let body = EventBody::WorldEventUpdated {
        event: summary(&event, state.character.id),
    };
    emit(state, line, body);
}

fn rule_error(error: EventError) -> ContributeError {
    match error {
        EventError::NotActive(_) | EventError::PastDeadline => ContributeError::NotActive,
        EventError::NotAccepted(_) | EventError::ZeroAmount => ContributeError::NotAccepted,
        EventError::InvalidTransition(_) | EventError::UnknownTemplate(_) => {
            ContributeError::UnknownEvent
        }
    }
}
