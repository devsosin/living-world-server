//! AI 연출 서술 반영 (SRV-71, D-108): ai-worker 가 보낸 서술을 **이미 기록된** 이벤트에 입힌다.
//! 사실(`kind`·`payload`·`text`)과 `state_version` 은 바뀌지 않는다. 반영하면 새 `seq` 의 `staging_updated` 를 방송한다(D-119). 서술이 사실을 바꾸거나(새 수치) 이벤트가 없거나
//! 이미 AI 서술이면 거절하고, 템플릿 서술이 그대로 남는다. 반영한 서술은 상태 문서에 저장되어 재시작 뒤에도 같다.

use living_world_ai_client::check_staging;
use living_world_protocol::{AiLayer, EventBody, EventStaging, LineSource, StagingProposal};
use thiserror::Error;

use crate::world::errors::WorldError;
use crate::world::repository::WorldStore;
use crate::world::types::WorldState;

/// 서술을 반영하지 않은 이유. 상태는 그대로다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum StagingReject {
    /// 그 순번의 이벤트가 로그에 없다.
    #[error("unknown_event")]
    UnknownEvent,
    /// 이미 AI 서술이 입혀져 있다 (한 번만).
    #[error("already_staged")]
    AlreadyStaged,
    /// 서술이 사실을 바꾸거나 형식이 맞지 않는다.
    #[error("invalid_text")]
    InvalidText,
}

/// 서술 하나를 반영한다. 거절은 `Ok(Err(..))` 다.
///
/// # Errors
/// 월드 액터가 멈췄을 때.
pub(in crate::world) async fn apply(
    store: &WorldStore,
    proposal: StagingProposal,
) -> Result<Result<(), StagingReject>, WorldError> {
    store.run(move |state| apply_in(state, &proposal)).await
}

/// 액터 안에서 반영한다.
pub(in crate::world) fn apply_in(
    state: &mut WorldState,
    proposal: &StagingProposal,
) -> Result<(), StagingReject> {
    let result = check(state, proposal);
    match result {
        Ok(()) => {
            let staging = EventStaging {
                text: proposal.text.trim().to_owned(),
                source: LineSource::Ai,
            };
            state.events.restage(proposal.event_seq, staging.clone());
            // 이미 방송된 이벤트라 라이브 구독자에게는 새 `seq` 의 갱신 이벤트로 알린다 (D-119). 상태 버전은 올리지 않는다.
            state.append_event(
                "연출 서술이 갱신됐다.".to_owned(),
                EventBody::StagingUpdated {
                    event_seq: proposal.event_seq,
                    staging,
                },
            );
            tracing::info!(seq = proposal.event_seq.0, "AI 연출 서술을 반영했다");
        }
        Err(reason) => {
            state.ai.record_fallback(AiLayer::Individual);
            tracing::info!(seq = proposal.event_seq.0, %reason, "AI 연출 서술을 거절했다");
        }
    }
    result
}

fn check(state: &WorldState, proposal: &StagingProposal) -> Result<(), StagingReject> {
    let event = state
        .events
        .get(proposal.event_seq)
        .ok_or(StagingReject::UnknownEvent)?;
    if event
        .staging
        .as_ref()
        .is_some_and(|staging| staging.source != LineSource::Template)
    {
        return Err(StagingReject::AlreadyStaged);
    }
    check_staging(&event.text, &proposal.text).map_err(|_| StagingReject::InvalidText)
}

#[cfg(test)]
mod tests;
