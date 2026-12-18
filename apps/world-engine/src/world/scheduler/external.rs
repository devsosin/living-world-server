//! 바깥 스케줄러(scheduler-worker) 모드: 명령 큐(D-105 A)에서 명령을 집어 월드 액터에 제출한다.
//! 상태는 직접 건드리지 않고, 큐가 한 명령을 한 처리자에게만 주므로 같은 명령은 한 번만 처리된다.

use std::sync::Arc;
use std::time::Duration;

use living_world_protocol::{Command, CommandOutcome, ProposalEnvelope};
use living_world_storage::{ClaimedCommand, CommandQueue, NewReview, ProposalReviewStore};
use serde_json::{Value, json};
use tokio::time::sleep;

use crate::clock::Clock;
use crate::world::errors::WorldError;
use crate::world::repository::WorldStore;
use crate::world::usecase;

/// 명령이 없을 때 큐를 다시 보는 간격.
const POLL_INTERVAL: Duration = Duration::from_millis(200);

/// 큐 오류 뒤 다시 시도하기까지 쉬는 시간.
const ERROR_BACKOFF: Duration = Duration::from_secs(1);

/// 집은 명령의 lease 길이 (명령 하나는 몇 ms 면 끝난다. 죽은 처리자의 명령이 이 시간 뒤 다시 풀린다).
const LEASE_MS: u64 = 30_000;

/// 월드가 명령을 어디서 받는가.
#[derive(Debug)]
pub struct CommandSource {
    pub queue: Arc<dyn CommandQueue>,
    pub world_id: String,
    /// lease 소유자 이름 (프로세스마다 다르게).
    pub consumer: String,
    /// AI 제안 검토 큐 (SRV-179): `ReviewProposal` 명령이 여기에 쌓인다.
    pub reviews: Arc<dyn ProposalReviewStore>,
}

/// 명령 소비 태스크를 띄운다 (tokio 런타임 안에서 부른다). 월드 액터가 멈추면 끝난다.
pub fn spawn(store: WorldStore, clock: Arc<dyn Clock>, source: CommandSource) {
    tokio::spawn(async move { run(store, clock, source).await });
}

async fn run(store: WorldStore, clock: Arc<dyn Clock>, source: CommandSource) {
    loop {
        let now_ms = clock.now().server_time_ms;
        let claimed = source
            .queue
            .claim(&source.world_id, &source.consumer, LEASE_MS, now_ms)
            .await;
        match claimed {
            Ok(Some(command)) => {
                if handle(&store, &clock, &source, command).await.is_err() {
                    return;
                }
            }
            Ok(None) => sleep(POLL_INTERVAL).await,
            Err(error) => {
                tracing::warn!(%error, "명령 큐를 읽지 못했다");
                sleep(ERROR_BACKOFF).await;
            }
        }
    }
}

/// 명령 하나를 처리하고 결과를 쓴다. 월드 액터가 멈췄으면 `Err`.
async fn handle(
    store: &WorldStore,
    clock: &Arc<dyn Clock>,
    source: &CommandSource,
    claimed: ClaimedCommand,
) -> Result<(), WorldError> {
    let outcome = match decode(&claimed) {
        Ok(Command::SettleDue) => {
            usecase::settle(store, Arc::clone(clock)).await?;
            CommandOutcome::Done
        }
        Ok(Command::Proposal(envelope)) => {
            usecase::evaluate_proposal(store, Arc::clone(clock), envelope).await?;
            CommandOutcome::Done
        }
        Ok(Command::Staging(proposal)) => match usecase::apply_staging(store, proposal).await? {
            Ok(()) => CommandOutcome::Done,
            Err(reject) => CommandOutcome::Failed {
                reason: format!("staging_rejected:{reject}"),
            },
        },
        Ok(Command::ReviewProposal(envelope)) => {
            enqueue_review(source, &envelope, clock.now().server_time_ms).await
        }
        Ok(Command::QuestOffer(proposal)) => {
            match usecase::apply_quest_offer(store, proposal).await? {
                Ok(()) => CommandOutcome::Done,
                Err(reject) => CommandOutcome::Failed {
                    reason: format!("quest_offer_rejected:{reject}"),
                },
            }
        }
        Ok(_) | Err(_) => CommandOutcome::Failed {
            reason: format!("unsupported_command:{}", claimed.kind),
        },
    };
    let failed = matches!(outcome, CommandOutcome::Failed { .. });
    let body = serde_json::to_value(&outcome).unwrap_or(Value::Null);
    let written = source
        .queue
        .complete(
            claimed.id,
            &source.consumer,
            failed,
            body,
            clock.now().server_time_ms,
        )
        .await;
    match written {
        Ok(true) => {}
        // lease 를 잃었다: 다른 처리자가 이어받는다. 같은 명령의 처리는 멱등이라 상태가 두 번 바뀌지 않는다.
        Ok(false) => tracing::warn!(id = claimed.id, "명령의 lease 를 잃었다"),
        Err(error) => tracing::warn!(%error, id = claimed.id, "명령 결과를 쓰지 못했다"),
    }
    Ok(())
}

/// 제안을 검토 큐에 올린다: 검증도 적용도 하지 않는다 (관리자가 승인하면 그때 엔진의 제안 검증 경로를 탄다, SRV-179).
async fn enqueue_review(
    source: &CommandSource,
    envelope: &ProposalEnvelope,
    now_ms: u64,
) -> CommandOutcome {
    let Ok(payload) = serde_json::to_value(envelope) else {
        return CommandOutcome::Failed {
            reason: "review_encode_failed".into(),
        };
    };
    let review = NewReview {
        world_id: source.world_id.clone(),
        proposal_id: envelope.proposal_id.clone(),
        layer: envelope.layer.as_str().to_owned(),
        payload,
    };
    match source.reviews.submit_review(review, now_ms).await {
        // 같은 제안을 다시 보내도 한 번만 쌓인다 (멱등).
        Ok(_) => CommandOutcome::Done,
        Err(error) => {
            tracing::warn!(%error, "검토 큐에 쓰지 못했다");
            CommandOutcome::Failed {
                reason: "review_queue_unavailable".into(),
            }
        }
    }
}

/// 큐 행(`kind` + `payload`)을 명령 타입으로 읽는다. 내용이 없는 명령(`{}`·`null`)은 `payload` 없이 읽는다.
fn decode(claimed: &ClaimedCommand) -> Result<Command, serde_json::Error> {
    let empty = claimed.payload.is_null()
        || claimed
            .payload
            .as_object()
            .is_some_and(serde_json::Map::is_empty);
    let raw = if empty {
        json!({ "kind": claimed.kind })
    } else {
        json!({ "kind": claimed.kind, "payload": claimed.payload })
    };
    serde_json::from_value(raw)
}
