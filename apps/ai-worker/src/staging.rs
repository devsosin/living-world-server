//! 사건 연출 서술 구동 (SRV-71): 새로 기록된 사건 이벤트를 읽어 AI 에게 서술을 받고 `Command::Staging` 으로 제출한다.
//! 서술은 늦게 와도 되고 실패해도 된다: 어떤 `Fallback` 이든 제출하지 않으며 템플릿 서술이 그대로 남는다.
//! 한 번에 부르는 횟수는 상한이 있고(`MAX_PER_PASS`), 게이트웨이의 예산·차단기·타임아웃이 한 번 더 막는다.

use living_world_ai_client::{
    AiGateway, Fallback, LlmRequest, StagingBrief, dialogue_request, staging_request,
};
use living_world_protocol::{Command, EventSeq, StagingProposal, WorldEvent};
use living_world_storage::{CommandQueue, NewCommand, Submitted, WorldStorage};
use serde_json::Value;

use crate::dialogue::DialogueMemory;
use crate::quest::offer_quest;
use crate::submit::SubmitError;

/// 서술을 입히는 이벤트 종류: 사건의 시작·전개·결말과 전쟁 보고 (design/16 "선택적 서술").
const STAGED_KINDS: [&str; 4] = [
    "world_event_started",
    "world_event_updated",
    "world_event_resolved",
    "war_report",
];

/// 한 번의 확인에서 읽는 이벤트 수와 AI 를 부르는 횟수 상한.
const READ_LIMIT: u32 = 50;
const MAX_PER_PASS: usize = 5;

/// 한 번의 확인 결과.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StagingPass {
    /// 다음에 읽기 시작할 마지막 확인 순번.
    pub cursor: EventSeq,
    /// 서술을 제출한 수.
    pub submitted: usize,
    /// 폴백(템플릿 유지)으로 끝난 수. AI 가 꺼져 있으면 부르지 않으므로 세지 않는다.
    pub fell_back: usize,
}

/// 서술 대상 이벤트의 종류 코드 (대상이 아니면 `None`).
pub fn staged_kind(event: &WorldEvent) -> Option<String> {
    let value = serde_json::to_value(&event.body).ok()?;
    let kind = value.get("kind")?.as_str()?.to_owned();
    STAGED_KINDS.contains(&kind.as_str()).then_some(kind)
}

/// 이벤트 하나의 서술을 AI 에게 받아 제출한다.
///
/// # Errors
/// AI 를 쓸 수 없거나(`Fallback`) 큐에 넣지 못했을 때. 폴백이면 템플릿 서술이 남는다.
pub async fn stage_and_submit(
    gateway: &AiGateway,
    queue: &dyn CommandQueue,
    world_id: &str,
    event: &WorldEvent,
    kind: String,
    now_ms: u64,
) -> Result<Submitted, SubmitError> {
    let request = staging_request(&StagingBrief {
        kind,
        text: event.text.clone(),
    });
    submit_staging(gateway, queue, world_id, event, request, now_ms).await
}

/// 요청 하나를 보내 받은 문장을 `Command::Staging` 으로 제출한다 (사건 서술·NPC 대사 공통).
async fn submit_staging(
    gateway: &AiGateway,
    queue: &dyn CommandQueue,
    world_id: &str,
    event: &WorldEvent,
    request: LlmRequest,
    now_ms: u64,
) -> Result<Submitted, SubmitError> {
    let text = gateway.stage(request, &event.text, now_ms).await?;
    let command = Command::Staging(StagingProposal {
        event_seq: event.seq,
        text,
    });
    let payload =
        serde_json::to_value(&command).map_or(Value::Null, |mut value| value["payload"].take());
    let submitted = queue
        .submit(
            NewCommand {
                world_id: world_id.to_owned(),
                kind: command.kind().to_owned(),
                payload,
                // 같은 이벤트의 서술은 한 번만 들어간다.
                idempotency_key: format!("staging:{world_id}:{}", event.seq.0),
            },
            now_ms,
        )
        .await?;
    Ok(submitted)
}

/// 호출 한 번의 결과를 센다: 제출은 `submitted`, 폴백은 `fell_back`, AI 가 꺼져 있으면 세지 않는다.
fn count(
    pass: &mut StagingPass,
    calls: &mut usize,
    outcome: Result<Submitted, SubmitError>,
) -> Result<(), SubmitError> {
    match outcome {
        Ok(_) => {
            *calls += 1;
            pass.submitted += 1;
        }
        Err(SubmitError::Fallback(Fallback::Disabled)) => {}
        Err(SubmitError::Fallback(_)) => {
            *calls += 1;
            pass.fell_back += 1;
        }
        Err(error) => return Err(error),
    }
    Ok(())
}

/// `cursor` 뒤에 새로 기록된 사건 이벤트와 주요 NPC 의 템플릿 대사를 훑어 서술을 요청한다. 폴백은 세고 넘어간다(재시도 없음).
/// NPC 대사(SRV-70)는 같은 `Command::Staging` 으로 늦게 입혀지고, 실패하면 템플릿 대사가 그대로 남는다.
///
/// # Errors
/// 이벤트를 읽지 못했거나 큐에 넣지 못했을 때.
pub async fn stage_new_events(
    gateway: &AiGateway,
    storage: &dyn WorldStorage,
    queue: &dyn CommandQueue,
    world_id: &str,
    cursor: EventSeq,
    memory: &mut DialogueMemory,
    now_ms: u64,
) -> Result<StagingPass, SubmitError> {
    let events = storage.events_after(world_id, cursor, READ_LIMIT).await?;
    let mut pass = StagingPass {
        cursor,
        submitted: 0,
        fell_back: 0,
    };
    let mut calls = 0;
    for event in &events {
        let request = match (staged_kind(event), memory.brief(event)) {
            (Some(kind), _) => Some(staging_request(&StagingBrief {
                kind,
                text: event.text.clone(),
            })),
            (None, Some(brief)) => Some(dialogue_request(&brief)),
            (None, None) => None,
        };
        if request.is_some() && calls == MAX_PER_PASS {
            break;
        }
        let started = memory.absorb(event);
        pass.cursor = event.seq;
        if let Some(request) = request {
            let outcome = submit_staging(gateway, queue, world_id, event, request, now_ms).await;
            count(&mut pass, &mut calls, outcome)?;
        }
        // 주요 NPC 와 새 대화가 시작됐으면 그 NPC 가 다음에 낼 의뢰 힌트를 AI 에게 묻는다 (SRV-178).
        if let (Some(npc), true) = (started, calls < MAX_PER_PASS)
            && let Some(ask) = memory.quest_ask(&npc)
        {
            let outcome = offer_quest(gateway, queue, world_id, event, &ask, now_ms).await;
            count(&mut pass, &mut calls, outcome)?;
        }
    }
    Ok(pass)
}

#[cfg(test)]
mod tests;
