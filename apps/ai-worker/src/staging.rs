//! 사건 연출 서술 구동 (SRV-71): 새로 기록된 사건 이벤트를 읽어 AI 에게 서술을 받고 `Command::Staging` 으로 제출한다.
//! 서술은 늦게 와도 되고 실패해도 된다: 어떤 `Fallback` 이든 제출하지 않으며 템플릿 서술이 그대로 남는다.
//! 한 번에 부르는 횟수는 상한이 있고(`MAX_PER_PASS`), 게이트웨이의 예산·차단기·타임아웃이 한 번 더 막는다.

use living_world_ai_client::{
    AiGateway, DialogueBrief, Fallback, LlmRequest, StagingBrief, dialogue_request, staging_request,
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

/// 월드의 이야기 흐름: 엔진이 연출 서술을 입히는 기본 캐릭터의 이벤트 기록.
#[derive(Debug, Clone, Copy)]
pub struct Story<'a> {
    pub world_id: &'a str,
    pub character: u64,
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

/// 요청 하나를 보내 받은 문장을 `Command::Staging` 으로 제출한다 (사건 서술).
async fn submit_staging(
    gateway: &AiGateway,
    queue: &dyn CommandQueue,
    world_id: &str,
    event: &WorldEvent,
    request: LlmRequest,
    now_ms: u64,
) -> Result<Submitted, SubmitError> {
    let text = gateway.stage(request, &event.text, now_ms).await?;
    submit_text(queue, world_id, event, text, now_ms).await
}

/// 받은 문장 하나를 그 이벤트의 `Command::Staging` 으로 제출한다.
async fn submit_text(
    queue: &dyn CommandQueue,
    world_id: &str,
    event: &WorldEvent,
    text: String,
    now_ms: u64,
) -> Result<Submitted, SubmitError> {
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

/// 이어지는 NPC 대사 줄들을 한 번의 호출로 받아 줄마다 제출한다. 검사에 걸린 줄은 제출하지 않아 템플릿 대사가 남는다.
/// 돌려주는 값은 제출한 줄 수.
async fn submit_dialogue(
    gateway: &AiGateway,
    queue: &dyn CommandQueue,
    world_id: &str,
    events: &[WorldEvent],
    brief: &DialogueBrief,
    now_ms: u64,
) -> Result<usize, SubmitError> {
    let texts = gateway
        .stage_lines(dialogue_request(brief), &brief.lines, now_ms)
        .await?;
    let mut submitted = 0;
    for (event, text) in events.iter().zip(texts) {
        if let Some(text) = text {
            submit_text(queue, world_id, event, text, now_ms).await?;
            submitted += 1;
        }
    }
    Ok(submitted)
}

/// 호출 한 번의 결과를 센다 (`Ok` 는 제출한 줄 수): 제출은 `submitted`, 폴백은 `fell_back`, AI 가 꺼져 있으면 세지 않는다.
fn count(
    pass: &mut StagingPass,
    calls: &mut usize,
    outcome: Result<usize, SubmitError>,
) -> Result<(), SubmitError> {
    match outcome {
        Ok(submitted) => {
            *calls += 1;
            pass.submitted += submitted;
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

/// 이야기 흐름(`story`)에서 `cursor` 뒤에 새로 기록된 사건 이벤트와 주요 NPC 의 템플릿 대사를 훑어 서술을 요청한다. 폴백은 세고 넘어간다(재시도 없음).
/// NPC 대사(SRV-70)는 같은 `Command::Staging` 으로 늦게 입혀지고, 실패하면 템플릿 대사가 그대로 남는다.
///
/// # Errors
/// 이벤트를 읽지 못했거나 큐에 넣지 못했을 때.
pub async fn stage_new_events(
    gateway: &AiGateway,
    storage: &dyn WorldStorage,
    queue: &dyn CommandQueue,
    story: Story<'_>,
    cursor: EventSeq,
    memory: &mut DialogueMemory,
    now_ms: u64,
) -> Result<StagingPass, SubmitError> {
    let Story {
        world_id,
        character,
    } = story;
    let events = storage
        .events_after(world_id, character, cursor, READ_LIMIT)
        .await?;
    let mut pass = StagingPass {
        cursor,
        submitted: 0,
        fell_back: 0,
    };
    let mut calls = 0;
    // 한 번의 호출로 묶인 뒤 줄들: 이미 보냈으므로 부르지 않고 기억과 커서만 반영한다.
    let mut batched = 0;
    for (index, event) in events.iter().enumerate() {
        if batched > 0 {
            batched -= 1;
            memory.absorb(event);
            pass.cursor = event.seq;
            continue;
        }
        let staged = staged_kind(event).map(|kind| {
            staging_request(&StagingBrief {
                kind,
                text: event.text.clone(),
            })
        });
        let dialogue = if staged.is_none() {
            memory.batch(&events[index..])
        } else {
            None
        };
        if (staged.is_some() || dialogue.is_some()) && calls == MAX_PER_PASS {
            break;
        }
        let started = memory.absorb(event);
        pass.cursor = event.seq;
        if let Some(request) = staged {
            let outcome = submit_staging(gateway, queue, world_id, event, request, now_ms)
                .await
                .map(|_| 1);
            count(&mut pass, &mut calls, outcome)?;
        } else if let Some((brief, lines)) = dialogue {
            memory.count_staged(event, lines);
            batched = lines - 1;
            let outcome = submit_dialogue(
                gateway,
                queue,
                world_id,
                &events[index..index + lines],
                &brief,
                now_ms,
            )
            .await;
            count(&mut pass, &mut calls, outcome)?;
        }
        // 주요 NPC 와 새 대화가 시작됐으면 그 NPC 가 다음에 낼 의뢰 힌트를 AI 에게 묻는다 (SRV-178).
        if let (Some(npc), true) = (started, calls < MAX_PER_PASS)
            && let Some(ask) = memory.quest_ask(&npc)
        {
            let outcome = offer_quest(gateway, queue, world_id, event, &ask, now_ms)
                .await
                .map(|_| 1);
            count(&mut pass, &mut calls, outcome)?;
        }
    }
    Ok(pass)
}

#[cfg(test)]
mod tests;
