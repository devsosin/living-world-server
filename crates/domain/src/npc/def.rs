//! NPC 정의 타입.

use serde::{Deserialize, Serialize};

use super::affinity::{AffinityBand, BondGreeting};
use super::persona::NpcPersona;
use crate::character::Job;
use crate::ids::{FactionId, LocationId, NpcId};

/// 모든 대화 트리가 시작하는 노드 ID.
pub const START_NODE: &str = "start";

/// NPC 하나의 정의. 같은 장소의 NPC 는 ID 순으로 나온다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NpcDef {
    pub id: NpcId,
    pub name: String,
    pub role: NpcRole,
    pub location: LocationId,
    /// 소속 세력. 무소속이면 없다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub faction: Option<FactionId>,
    /// 성격 키워드 (대사 어조의 근거, 다음 단계 AI 대사의 입력이기도 하다).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub traits: Vec<String>,
    /// 성격 데이터 (말수·어조·말버릇·말해도 되는 사실, SRV-479). 대사 프롬프트의 재료이고 없으면 성격 키워드만 쓴다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub persona: Option<NpcPersona>,
    /// 템플릿 대화 트리. `START_NODE` 노드가 반드시 있다.
    pub dialogue: Vec<DialogueNode>,
    /// 호감도 구간별 인사 대사 (낯선 사이는 시작 노드 그대로). 호감도를 쌓는 NPC 만 가진다.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub greetings: Vec<BondGreeting>,
}

impl NpcDef {
    /// 구간에 맞는 인사 대사: 그 구간 이하에서 가장 높은 구간의 것 (없으면 시작 노드 그대로).
    pub fn greeting(&self, band: AffinityBand) -> Option<&str> {
        self.greetings
            .iter()
            .filter(|greeting| greeting.band <= band)
            .max_by_key(|greeting| greeting.band)
            .map(|greeting| greeting.text.as_str())
    }

    /// 노드를 ID 로 찾는다.
    pub fn node(&self, id: &str) -> Option<&DialogueNode> {
        self.dialogue.iter().find(|node| node.id == id)
    }
}

/// NPC 역할 (클라이언트가 아이콘·분류에 쓴다).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NpcRole {
    /// 직업을 설명하고 제안하는 교관 (design/21).
    ClassInstructor,
    /// 경비·치안.
    Watch,
    /// 상인.
    Merchant,
    /// 주점 주인.
    Innkeeper,
    /// 적대 세력의 우두머리·정찰병.
    Scout,
}

/// 대화 노드 하나: NPC 의 대사 한 줄과 플레이어가 고를 수 있는 선택지.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DialogueNode {
    /// 대화 안에서 유일한 노드 ID.
    pub id: String,
    pub text: String,
    /// 비어 있으면 이 노드에서 대화가 끝난다.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<DialogueChoice>,
}

impl DialogueNode {
    /// 선택지를 ID 로 찾는다.
    pub fn choice(&self, id: &str) -> Option<&DialogueChoice> {
        self.choices.iter().find(|choice| choice.id == id)
    }
}

/// 선택지 하나. 노드 안에서 ID 가 유일하다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DialogueChoice {
    pub id: String,
    pub label: String,
    /// 다음 노드. 없으면 선택 뒤 대화가 끝난다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
    /// 고르면 시도하는 행동. 요건 검증은 서버가 평소 행동과 같이 한다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<ChoiceAction>,
}

/// 선택지가 묶일 수 있는 허용 행동 (design/21: 선택은 `choose_class`·`advance_class` 로만 일어난다).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum ChoiceAction {
    ChooseClass {
        class: Job,
    },
    AdvanceClass {
        class: Job,
    },
    /// NPC 이벤트를 완료한다 (한 번만). 완료는 직업 요건 `event_completed` 가 읽는다.
    CompleteEvent {
        event: String,
    },
}
