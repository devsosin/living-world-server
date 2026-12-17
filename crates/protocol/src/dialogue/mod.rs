//! NPC 대화·직업 제안 계약 (design/15 "NPC 대화·직업 제안", design/21·08, D-106 D·D-113).
//!
//! 대화는 **선택지만** 있다: 자유 입력 필드는 없다. 선택지는 서버가 만든 허용 행동에만 묶이고,
//! 선택의 상태 변경은 평소 행동(`choose_class`·`advance_class`)과 같은 검증을 거친다. 모두 선택 필드·새 행동·새 이벤트이므로
//! `PROTOCOL_VERSION` 은 1 그대로이고, 필드가 없으면 클라이언트는 "NPC 없음" 으로 본다(옛 서버 호환).
//!
//! 제출 방식 (`POST /actions`, 새 필드는 `choice_id` 하나):
//! - `talk_npc`: `target_id` = `npcs_here[].npc_id`. 대화가 열리고 `dialogue_line` 이 온다.
//! - `dialogue_choose`: `target_id` = 열린 대화의 `dialogue_id`, `choice_id` = 마지막 `dialogue_line.choices[].choice_id`.
//! - `dialogue_end`: `target_id` = `dialogue_id`. 대화를 닫는다.
//!
//! 이벤트 직업(SRV-174): `complete_event` 선택지가 NPC 이벤트를 끝내면 `npc_event_completed` 가 오고, 그 이벤트를 요건으로 가진 직업은 `source: event` 제안이 된다.
//!
//! NPC 호감도(design/35, D-155 B): 값은 서버만 안다. 스냅샷 `npcs_here[].bond`·이벤트 `npc_bond_changed`·`dialogue_line.tone` 은 거친 구간 ID(`stranger`·`acquaintance`·`trusted`·`disciple`)만 싣는다.
//!
//! 직업 제안(SRV-173): 제안은 스냅샷 `class_offers` 와 `class_offer_available`·`class_offer_withdrawn` 이벤트로 오고, 고르는 길은
//! 평소 `choose_class`·`advance_class`(`target_id` = `class_id`)뿐이다. 열린 대화는 스냅샷 `dialogue`(`OpenDialogue`)에도 있다.

use living_world_domain::ids::NpcId;
use living_world_domain::npc::{AffinityBand, NpcRole};
use serde::{Deserialize, Serialize};

use crate::growth::CharacterJob;

/// 잠긴 항목의 이름.
pub const LOCKED_CLASS_NAME: &str = "???";

/// 대화 한 줄·제안 문구가 어디서 왔는지. PHASE 2 는 항상 `template`, `ai` 는 PHASE 3 이 같은 계약 위에 얹는다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LineSource {
    Template,
    Ai,
}

/// 스냅샷 `npcs_here[]`: 지금 있는 장소의 NPC. 장소의 NPC 는 ID 순이고 재시작 뒤에도 같다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NpcHere {
    /// 요청 `talk_npc` 의 `target_id`.
    pub npc_id: NpcId,
    pub name: String,
    pub role: NpcRole,
    /// 지금 말을 걸 수 있는가 (정지해 있고 전투·던전 중이 아닐 때). `false` 면 `talk_npc` 는 거절된다.
    pub can_talk: bool,
    /// 이 NPC 가 플레이어를 대하는 거친 구간 (호감도를 쌓는 NPC 만, design/35 D-155 B). 값은 없고 구간 ID 뿐이다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bond: Option<AffinityBand>,
}

/// 대화 문구: 본문과 출처.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DialogueText {
    pub text: String,
    pub source: LineSource,
}

/// 선택지 하나. 문구는 서버 템플릿이고 눌러 보내는 값은 `choice_id` 뿐이다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DialogueChoiceView {
    pub choice_id: String,
    pub label: String,
}

/// `dialogue_ended.outcome`: 대화가 어떻게 끝났는가. 생략하면 알 수 없는 사유로 본다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DialogueOutcome {
    /// 대화 트리가 끝까지 갔다.
    Completed,
    /// 플레이어가 `dialogue_end` 로 닫았다.
    Left,
    /// 서버가 닫았다 (이동 시작·전투 같은 장소 이탈).
    Interrupted,
}

/// 스냅샷 `dialogue`: 지금 열려 있는 NPC 대화의 마지막 줄. 이벤트 기록을 거슬러 올라가지 않고도 대화 패널을 다시 열 수 있다.
/// 대화 세션은 저장하지 않으므로 재시작 뒤에는 없다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenDialogue {
    /// 요청 `dialogue_choose`·`dialogue_end` 의 `target_id`.
    pub dialogue_id: String,
    pub npc_id: NpcId,
    pub line: DialogueText,
    /// 지금 고를 수 있는 선택지 (`dialogue_line.choices` 와 같다).
    pub choices: Vec<DialogueChoiceView>,
}

/// 직업 제안의 출처 (design/21 "직업 획득 경로").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClassOfferSource {
    /// 직업 전문가 NPC 의 제안.
    Npc,
    /// 자각·시스템 알림 ("전직이 가능합니다").
    Realization,
    /// 이벤트 직업.
    Event,
}

/// 스냅샷 `class_offers[]`: 지금 받을 수 있는 직업 제안. **만료 시각이 없다**: 요건이 깨지면(다른 직업으로 바뀐 경우)
/// 서버가 목록에서 빼고 `class_offer_withdrawn` 을 보낸다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClassOffer {
    /// 결정적 ID (`offer_<source>_<class_id>`).
    pub offer_id: String,
    pub class_id: CharacterJob,
    pub source: ClassOfferSource,
    /// `source` 가 `npc` 일 때 제안한 NPC.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_npc_id: Option<NpcId>,
}

/// 스냅샷 `locked_class_offers[]`: 아직 요건을 채우지 못해 잠긴 직업의 **존재만** 알리는 항목 (G-2). 이름은 늘 `???` 이고 직업 ID·요건·힌트는 없다.
/// 요건을 채우면 이 항목이 사라지고 `class_offers` 에 진짜 제안이 생긴다. 항목 `offer_id` 는 종류·순서로 정한 자리값이라 요청에 쓰지 않는다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LockedClassOffer {
    /// `locked_<kind>_<순번>` (순번은 종류별 0부터).
    pub offer_id: String,
    /// 기본 직업(`basic`)인지 전직(`advanced`)인지만 알린다.
    pub kind: LockedClassKind,
    /// 항상 `???`.
    pub name: String,
}

/// 잠긴 직업의 종류.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LockedClassKind {
    Basic,
    Advanced,
}

#[cfg(test)]
mod tests;
