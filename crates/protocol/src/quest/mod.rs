//! NPC 의뢰 계약 (SRV-178, design/08·09·15, D-106 D). 모두 선택 필드·새 이벤트·새 명령이므로 `PROTOCOL_VERSION` 은 1 그대로이고,
//! 필드가 없으면 클라이언트는 "의뢰 없음" 으로 본다 (옛 서버 호환).
//!
//! 의뢰는 **대화 선택지**로만 오간다: 서버가 조건(역할·레벨·한 번에 하나·한 번씩·쿨다운)을 통과한 NPC 의 시작 노드에 선택지
//! `quest_ask` 를 더하고, 그것을 고르면 제안 줄과 선택지 `quest_accept`·`quest_decline` 이 온다 (`dialogue_choose` 의 `choice_id`).
//! 제안 문구는 템플릿이거나 AI(`line.source: "ai"`)이고, 목표·보상은 항상 서버 표에서 온다.

use living_world_domain::ids::NpcId;
use serde::{Deserialize, Serialize};

/// 스냅샷 `quests[]`: 진행 중인 의뢰.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestView {
    /// 의뢰 템플릿 ID (같은 의뢰는 한 번에 하나뿐이라 ID 로 충분하다).
    pub quest_id: String,
    pub title: String,
    /// 맡긴 NPC.
    pub npc_id: NpcId,
    pub progress: u32,
    pub goal: u32,
    /// 끝내도 다시 맡을 수 있는 의뢰(아르바이트)인가. 아니면 필드가 없다.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub repeatable: bool,
    /// 하루에 끝낼 수 있는 최대 건수 (아르바이트만, design/35 §3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub daily_limit: Option<u32>,
    /// 오늘(게임 날짜) 끝낸 건수 (아르바이트만). 날짜가 바뀌면 0 부터다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub done_today: Option<u32>,
}

/// NPC 의 AI 가 제안하는 의뢰 선택 (ai-worker → world-engine 명령 `quest_offer`, SRV-178).
/// AI 는 허용 템플릿 중 하나를 고르고 제안 문구만 쓴다. 엔진이 템플릿·NPC 역할·문구의 사실(숫자)을 다시 검증한 뒤에만 힌트로 받아들이고,
/// 조건을 만족해 제안이 열릴 때 쓴다. 목표·보상은 이 명령에 실리지 않는다 (서버 표만 쓴다).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestOfferProposal {
    pub npc_id: NpcId,
    pub template_id: String,
    pub text: String,
}

#[cfg(test)]
mod tests;
