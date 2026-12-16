//! AI 제안 평가 (SRV-67): 스키마를 통과한 제안을 지금 상태로 검증해 결정을 기록한다.
//! 여기서는 상태를 바꾸지 않는다: 확정(반영)은 계층별 이슈(Chief SRV-68, World SRV-69)가 이 결정 뒤에 잇는다.
//! 거부된 제안은 사유와 함께 서버 전용 기록(`proposal_decided`)에 남고, 그 틱은 규칙 정책이 정한다.

use std::sync::Arc;

use living_world_ai_client::{Accepted, ValidationContext, decided, validate};
use living_world_domain::ids::FactionId;
use living_world_domain::time::GameTime;
use living_world_protocol::{ProposalDecided, ProposalEnvelope};

use crate::clock::Clock;
use crate::world::constants::PROPOSAL_MAX_STALE_VERSIONS;
use crate::world::errors::WorldError;
use crate::world::faction::chief_inputs;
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
    let result = validate(envelope, &ctx, &mut state.proposals.seen);
    let record = decided(envelope, &result);
    match &result {
        Ok(Accepted::Chief { .. } | Accepted::World(_)) => {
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
