//! 사건 생애: 시작(제안 → 검증 → 활성) → 기여 → 종결 → 후속 사건. 상태가 바뀔 때마다 이벤트를 확정한다.

use std::iter::once;

use living_world_domain::event::{ContributionKind, EventState};
use living_world_domain::event::{EventOutcome, EventTemplate, WorldEvent, template};
use living_world_domain::ids::{EventId, FactionId, RegionId};
use living_world_domain::time::GameTime;
use living_world_protocol::{EventBody, WorldEventId, WorldEventOutcome};
use living_world_rules::events::{
    Closing, Followup, ORC_FACTION, SpawnContext, activate, cancel as rules_cancel,
    close_by_war as rules_close_by_war, contribute, followup, open, plan, settle,
};
use living_world_rules::random::SeededRandom;
use living_world_rules::war::WarOutcome;

use super::constants::{CHIEF_ASSIST_PERCENT, FINISHED_EVENT_KEEP, NPC_CONTRIBUTOR};
use super::effects::apply;
use super::state::Politics;
use super::text::{self, Names};
use super::view::summary;
use crate::world::types::WorldState;
use crate::world::usecase::emit::emit_world;
use crate::world::war::{self, Shift};

/// 사건을 열고(제안 → 활성) `world_event_started` 를 확정한다.
pub(in crate::world) fn start(
    state: &mut WorldState,
    template: &'static EventTemplate,
    region: RegionId,
    factions: Vec<FactionId>,
    cause: Option<EventId>,
    escalation: u8,
    now: GameTime,
) -> Option<EventId> {
    let id = state.politics.next_event_id();
    let mut event = open(
        template,
        id.clone(),
        region,
        factions,
        now,
        cause,
        escalation,
    );
    activate(&mut event).ok()?;
    let garrison = state
        .politics
        .territory(&event.region)
        .map_or(0, |t| t.garrison);
    let line = text::started(names(state), &event, garrison);
    state.politics.events.push(event.clone());
    emit_world(state, &line, |viewer| EventBody::WorldEventStarted {
        event: summary(&event, viewer),
    });
    // 국경전이면 양측 병력을 편성해 전쟁을 시작한다 (단계 예약 포함).
    if template.is_conflict {
        war::start(state, &event, now);
    }
    Some(id)
}

/// 사건이 해결 조건이나 시한에 닿았으면 종결하고 결과·후속 사건을 확정한다. 종결했으면 `true`.
pub(in crate::world) fn close_if_due(state: &mut WorldState, id: &EventId, now: GameTime) -> bool {
    let Some(event) = state.politics.event_mut(id) else {
        return false;
    };
    let Some(template) = template(&event.template.0) else {
        return false;
    };
    let closing = match settle(event, template, now) {
        Ok(Some(closing)) => closing,
        _ => return false,
    };
    let event = event.clone();
    conclude(state, template, &event, closing, now);
    true
}

/// 전쟁이 끝났을 때 국경전 사건을 종결한다 (방어 성공 → success, 점령 → failure, 휴전 → expired).
pub(in crate::world) fn close_by_war(
    state: &mut WorldState,
    id: &EventId,
    result: WarOutcome,
    now: GameTime,
) {
    let Some(event) = state.politics.event_mut(id) else {
        return;
    };
    let Some(template) = template(&event.template.0) else {
        return;
    };
    let Ok(closing) = rules_close_by_war(event, result, now) else {
        return;
    };
    let event = event.clone();
    conclude(state, template, &event, closing, now);
}

/// 종결을 확정한다: 결과 반영(국경전은 전쟁이 반영) → `world_event_resolved` → 통제권 변경 → 후속 사건.
fn conclude(
    state: &mut WorldState,
    template: &'static EventTemplate,
    event: &WorldEvent,
    closing: Closing,
    now: GameTime,
) {
    let shift = match closing.conflict {
        Some(result) => war::finish(state, event, result),
        None => {
            apply(&mut state.politics, event, closing.outcome);
            None
        }
    };
    let line = text::resolved(names(state), event, closing.outcome, closing.conflict);
    emit_world(state, &line, |viewer| EventBody::WorldEventResolved {
        event: summary(event, viewer),
        outcome: wire_outcome(closing.outcome),
    });
    if let Some(shift) = shift {
        announce_shift(state, &event.id, shift);
    }
    if let Some(next) = followup(template, event, closing.outcome) {
        spawn_followup(state, event, next, now);
    }
}

/// 진행 중인 모든 사건을 `now` 기준으로 정산한다.
pub(super) fn settle_all(state: &mut WorldState, now: GameTime) {
    let open: Vec<EventId> = state
        .politics
        .events
        .iter()
        .filter(|e| e.state == EventState::Active)
        .map(|e| e.id.clone())
        .collect();
    for id in open {
        close_if_due(state, &id, now);
    }
}

/// 조건이 맞는 새 사건을 밀도 상한 안에서 연다.
pub(super) fn spawn(state: &mut WorldState, now: GameTime) {
    // 세력 난수는 계획 동안 복사본으로 쓰고 끝나면 되돌려 쓴다 (계획이 상태를 빌려 보는 동안 난수를 바꿀 수 없다).
    let mut rng = SeededRandom::from_state(state.politics.rng.state());
    let plans = plan(
        &SpawnContext {
            now,
            regions: &state.map.regions,
            territories: &state.politics.territories,
            factions: &state.politics.factions,
            events: &state.politics.events,
        },
        &mut rng,
    );
    state.politics.rng = rng;
    for planned in plans {
        start(
            state,
            planned.template,
            planned.region,
            planned.factions,
            None,
            0,
            now,
        );
    }
}

/// 세력(Chief)의 식량 보급이 그 세력의 보급 사건을 민다.
pub(super) fn assist(state: &mut WorldState, faction: &FactionId, food: u32, now: GameTime) {
    let target = state.politics.events.iter().find_map(|event| {
        let accepts = template(&event.template.0).is_some_and(|t| t.weights.supply > 0);
        (event.state == EventState::Active && accepts && event.factions.contains(faction))
            .then(|| (event.id.clone(), event.template.0.clone()))
    });
    let Some((id, template_id)) = target else {
        return;
    };
    let Some(template) = template(&template_id) else {
        return;
    };
    let Some(event) = state.politics.event_mut(&id) else {
        return;
    };
    if contribute(
        event,
        template,
        NPC_CONTRIBUTOR,
        ContributionKind::Supply,
        food * CHIEF_ASSIST_PERCENT / 100,
        now,
    )
    .is_err()
    {
        return;
    }
    let event = event.clone();
    let line = text::supplied(names(state), &event, food);
    emit_world(state, &line, |viewer| EventBody::WorldEventUpdated {
        event: summary(&event, viewer),
    });
    close_if_due(state, &id, now);
}

/// 운영자 취소 (SRV-78): 아직 끝나지 않은 사건(제안·진행 중)을 결과 없이 거둔다. 보상·피해·통제권 변화는 일어나지 않고, 국경전이면 전쟁 기록도 거둔다
/// (남은 `WarStage` 작업은 기록이 없어 아무 일도 하지 않는다). 이미 끝난 사건은 건드리지 않는다.
///
/// # Errors
/// 사건이 없거나(`None`) 이미 끝났으면(`Some(상태)`).
pub(in crate::world) fn cancel(
    state: &mut WorldState,
    id: &EventId,
    now: GameTime,
) -> Result<WorldEvent, Option<EventState>> {
    let event = state.politics.event_mut(id).ok_or(None)?;
    rules_cancel(event, now).map_err(|_| Some(event.state))?;
    let event = event.clone();
    state.politics.wars.retain(|active| &active.event != id);
    let line = text::cancelled(names(state), &event);
    emit_world(state, &line, |viewer| EventBody::WorldEventUpdated {
        event: summary(&event, viewer),
    });
    Ok(event)
}

/// 끝난 사건을 오래된 것부터 잊는다 (쿨다운·최근 소식에 필요한 만큼만 남긴다).
pub(super) fn prune(politics: &mut Politics) {
    let finished = politics
        .events
        .iter()
        .filter(|e| e.state.is_terminal())
        .count();
    let mut drop = finished.saturating_sub(FINISHED_EVENT_KEEP);
    politics.events.retain(|event| {
        if drop > 0 && event.state.is_terminal() {
            drop -= 1;
            return false;
        }
        true
    });
}

fn spawn_followup(state: &mut WorldState, event: &WorldEvent, next: Followup, now: GameTime) {
    let Some(template) = template(next.template) else {
        return;
    };
    let region = next
        .region
        .map_or_else(|| event.region.clone(), RegionId::new);
    let factions = match next.region {
        Some(_) => {
            let defender = state
                .politics
                .territory(&region)
                .map(|t| t.controller.clone());
            once(FactionId::new(ORC_FACTION)).chain(defender).collect()
        }
        None => event.factions.clone(),
    };
    start(
        state,
        template,
        region,
        factions,
        Some(event.id.clone()),
        next.escalation,
        now,
    );
}

fn announce_shift(state: &mut WorldState, cause: &EventId, shift: Shift) {
    let line = text::territory_changed(names(state), &shift.region, &shift.from, &shift.to);
    emit_world(state, &line, |_| EventBody::TerritoryChanged {
        region_id: shift.region.clone(),
        from: shift.from.clone(),
        to: shift.to.clone(),
        cause: Some(WorldEventId(cause.0.clone())),
    });
}

fn names(state: &WorldState) -> Names<'_> {
    Names {
        regions: &state.map.regions,
        factions: &state.politics.factions,
    }
}

fn wire_outcome(outcome: EventOutcome) -> WorldEventOutcome {
    match outcome {
        EventOutcome::Success => WorldEventOutcome::Success,
        EventOutcome::Failure => WorldEventOutcome::Failure,
        EventOutcome::Expired => WorldEventOutcome::Expired,
    }
}
