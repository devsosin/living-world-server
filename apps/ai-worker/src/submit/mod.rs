//! 제안 한 건: 게이트웨이로 AI 에게 묻고, 스키마를 통과한 본문을 봉투에 담아 명령 큐에 넣는다.

use living_world_ai_client::{AiGateway, Fallback, LlmRequest};
use living_world_protocol::{AiLayer, Command, ProposalEnvelope};
use living_world_storage::{CommandQueue, NewCommand, StorageError, Submitted};
use serde_json::Value;
use thiserror::Error;

/// 제안을 내지 못한 이유.
#[derive(Debug, Error)]
pub enum SubmitError {
    /// AI 를 쓸 수 없다. 규칙·템플릿으로 계속하면 된다 (게임은 멈추지 않는다).
    #[error("AI 제안 없음: {0}")]
    Fallback(#[from] Fallback),
    #[error("명령 큐 오류: {0}")]
    Queue(#[from] StorageError),
}

/// 누구의 어떤 상태를 근거로 하는 제안인가.
#[derive(Debug, Clone)]
pub struct ProposalJob {
    pub world_id: String,
    pub layer: AiLayer,
    /// Chief 면 세력 ID, World 면 `world`.
    pub proposer: String,
    /// 입력 요약을 만든 월드 상태 버전.
    pub based_on_version: u64,
}

impl ProposalJob {
    /// 같은 작업이면 같은 ID 라 같은 제안을 두 번 제출해도 한 번만 들어간다.
    fn proposal_id(&self) -> String {
        format!(
            "{}:{:?}:{}:{}",
            self.world_id, self.layer, self.proposer, self.based_on_version
        )
        .to_lowercase()
    }
}

/// AI 에게 제안을 받아 `Command::Proposal` 로 큐에 넣는다.
///
/// # Errors
/// AI 를 쓸 수 없거나(`Fallback`) 큐에 넣지 못했을 때.
pub async fn propose_and_submit(
    gateway: &AiGateway,
    queue: &dyn CommandQueue,
    job: &ProposalJob,
    request: LlmRequest,
    now_ms: u64,
) -> Result<Submitted, SubmitError> {
    let body = gateway.propose(job.layer, request, now_ms).await?;
    let envelope = ProposalEnvelope {
        proposal_id: job.proposal_id(),
        layer: job.layer,
        proposer: job.proposer.clone(),
        based_on_version: job.based_on_version,
        body,
    };
    let idempotency_key = envelope.proposal_id.clone();
    let command = Command::Proposal(envelope);
    let payload =
        serde_json::to_value(&command).map_or(Value::Null, |mut value| value["payload"].take());
    let submitted = queue
        .submit(
            NewCommand {
                world_id: job.world_id.clone(),
                kind: command.kind().to_owned(),
                payload,
                idempotency_key,
            },
            now_ms,
        )
        .await?;
    Ok(submitted)
}

#[cfg(test)]
mod tests;
