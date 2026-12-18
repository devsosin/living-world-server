//! AI 제안 평가 (SRV-67): 스키마를 통과한 제안을 지금 상태로 검증해 결정을 기록한다.
//! 상태(자원·외교)는 여기서 바꾸지 않는다: 통과한 Chief 제안은 계획으로 맡겨 두고 다음 세력 틱이 확정한다 (SRV-68). 통과한 World 제안은 규칙 기반 시작과 같은 길로 곧바로 사건을 연다 (SRV-69).
//! 거부된 제안은 사유와 함께 서버 전용 기록(`proposal_decided`)에 남고, 그 틱은 규칙 정책이 정한다.

use std::sync::Arc;

use living_world_ai_client::{Accepted, ValidationContext, decided, validate};
use living_world_domain::ids::FactionId;
use living_world_domain::time::GameTime;
use living_world_protocol::{AiMode, ProposalDecided, ProposalEnvelope, RejectReason};
use living_world_rules::events::{ai_event_budget_left, prune_ai_event_log};

use crate::clock::Clock;
use crate::world::constants::PROPOSAL_MAX_STALE_VERSIONS;
use crate::world::errors::WorldError;
use crate::world::faction::chief_inputs;
use crate::world::faction::lifecycle::start;
use crate::world::repository::WorldStore;
use crate::world::types::WorldState;

/// 제안 하나를 평가해 결정을 기록하고 돌려준다.
///
/// # Errors
/// 월드 액터가 멈췄을 때.
pub(in crate::world) async fn evaluate(
    store: &WorldStore,
    clock: Arc<dyn Clock>,
    envelope: ProposalEnvelope,
) -> Result<ProposalDecided, WorldError> {
    store
        .run(move |state| evaluate_in(state, &envelope, clock.now().game_time))
        .await
}

/// 관리자가 승인한 제안을 평가한다 (SRV-179): 검토한 사람이 지금 상태를 보고 승인했으므로 낡음 검사의 기준 버전만 지금 버전으로 맞추고,
/// 나머지 검증·적용은 `evaluate` 와 같은 길(`evaluate_in`)을 탄다. 검토 큐는 검증 규칙을 따로 갖지 않는다.
///
/// # Errors
/// 월드 액터가 멈췄을 때.
pub(crate) async fn evaluate_approved(
    store: &WorldStore,
    clock: Arc<dyn Clock>,
    mut envelope: ProposalEnvelope,
) -> Result<ProposalDecided, WorldError> {
    store
        .run(move |state| {
            envelope.based_on_version = state.state_version.0;
            evaluate_in(state, &envelope, clock.now().game_time)
        })
        .await
}

/// 액터 안에서 평가한다.
pub(in crate::world) fn evaluate_in(
    state: &mut WorldState,
    envelope: &ProposalEnvelope,
    now: GameTime,
) -> ProposalDecided {
    let proposer = FactionId(envelope.proposer.clone());
    let (risk, trade_blocked) = if state.politics.faction(&proposer).is_some() {
        chief_inputs(&state.politics, &state.map.regions, &proposer)
    } else {
        (0, false)
    };
    let ctx = ValidationContext {
        state_version: state.state_version.0,
        max_stale_versions: PROPOSAL_MAX_STALE_VERSIONS,
        now,
        factions: &state.politics.factions,
        territories: &state.politics.territories,
        regions: &state.map.regions,
        events: &state.politics.events,
        risk,
        trade_blocked,
    };
    let mut result = validate(envelope, &ctx, &mut state.proposals.seen);
    // Chief 제안은 AI Chief 를 켠 세력만 쓸 수 있다 (D-107, 기본 꺼짐).
    if matches!(result, Ok(Accepted::Chief { .. })) && !state.politics.is_ai_chief(&proposer) {
        result = Err(RejectReason::NotEnabled);
    }
    // World 제안은 AI 가 켜져 있을 때만, 게임 하루 콘텐츠 예산 안에서만 사건을 연다 (SRV-69, D-107).
    if matches!(result, Ok(Accepted::World(_))) {
        prune_ai_event_log(&mut state.politics.ai_events, now);
        if state.ai.mode() == AiMode::Off {
            result = Err(RejectReason::NotEnabled);
        } else if !ai_event_budget_left(&state.politics.ai_events, now) {
            result = Err(RejectReason::ContentBudget);
        }
    }
    let record = decided(envelope, &result);
    match &result {
        Ok(Accepted::Chief {
            faction, action, ..
        }) => {
            // 확정은 다음 세력 틱이 한다 (같은 `commit` 으로 다시 검증). 여기서는 계획으로 맡겨 둘 뿐이다.
            state.politics.set_plan(faction.clone(), action.clone());
            tracing::info!(layer = ?envelope.layer, proposer = %envelope.proposer, "AI 제안이 검증을 통과했다");
        }
        Ok(Accepted::World(plan)) => {
            // 사건 시작은 규칙 기반 시작(`spawn`)과 같은 길(`lifecycle::start`)로 확정한다: 이벤트·전쟁 편성이 똑같다.
            // 세력을 비워 보내면 규칙 기반 시작처럼 그 지역을 통제하는 세력이 참여한다.
            let mut factions = plan.factions.clone();
            if factions.is_empty() {
                factions.extend(
                    state
                        .politics
                        .territory(&plan.region)
                        .map(|territory| territory.controller.clone()),
                );
            }
            start(
                state,
                plan.template,
                plan.region.clone(),
                factions,
                None,
                0,
                now,
            );
            state.politics.ai_events.push(now);
            tracing::info!(layer = ?envelope.layer, proposer = %envelope.proposer, "AI 제안이 검증을 통과했다");
        }
        Err(reason) => {
            state.ai.record_fallback(envelope.layer);
            tracing::info!(layer = ?envelope.layer, proposer = %envelope.proposer, reason = reason.code(), "AI 제안을 거부했다");
        }
    }
    state.proposals.push(record.clone());
    record
}

#[cfg(test)]
mod tests;
