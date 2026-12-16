//! NPC 의뢰 제안 구동 (SRV-178, D-106 D): 플레이어가 주요 NPC 와 대화를 시작하면, 그 NPC 의 AI 에게 맡길 수 있는 의뢰 템플릿 중
//! 하나와 제안 문구를 묻고 `Command::QuestOffer` 로 제출한다. 엔진이 템플릿·역할·문구를 다시 검증한 뒤 **힌트**로만 받아
//! (조건 판정과 목표·보상은 서버 표), 제안이 열릴 때 쓴다. AI 가 꺼졌거나 실패하면 아무것도 제출하지 않고 템플릿 제안으로 진행한다.

use living_world_ai_client::{AiGateway, QuestBrief, quest_request};
use living_world_domain::ids::NpcId;
use living_world_protocol::{Command, QuestOfferProposal, WorldEvent};
use living_world_storage::{CommandQueue, NewCommand, Submitted};
use serde_json::Value;

use crate::submit::SubmitError;

/// 한 NPC 에게 물을 입력: 요약 입력과 허용 템플릿 ID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestAsk {
    pub npc: NpcId,
    pub brief: QuestBrief,
    pub allowed: Vec<String>,
}

/// 의뢰 힌트 하나를 AI 에게 받아 제출한다. 같은 대화(`event` 의 대화)에서는 한 번만 들어간다.
///
/// # Errors
/// AI 를 쓸 수 없거나(`Fallback`) 큐에 넣지 못했을 때.
pub async fn offer_quest(
    gateway: &AiGateway,
    queue: &dyn CommandQueue,
    world_id: &str,
    event: &WorldEvent,
    ask: &QuestAsk,
    now_ms: u64,
) -> Result<Submitted, SubmitError> {
    let pick = gateway
        .quest(quest_request(&ask.brief), &ask.allowed, now_ms)
        .await?;
    let command = Command::QuestOffer(QuestOfferProposal {
        npc_id: ask.npc.clone(),
        template_id: pick.template_id,
        text: pick.text,
    });
    let payload =
        serde_json::to_value(&command).map_or(Value::Null, |mut value| value["payload"].take());
    let submitted = queue
        .submit(
            NewCommand {
                world_id: world_id.to_owned(),
                kind: command.kind().to_owned(),
                payload,
                // 같은 대사 이벤트에서 시작된 의뢰 힌트는 한 번만 들어간다.
                idempotency_key: format!("quest_offer:{world_id}:{}", event.seq.0),
            },
            now_ms,
        )
        .await?;
    Ok(submitted)
}
