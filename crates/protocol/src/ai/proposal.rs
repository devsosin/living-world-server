//! AI 제안 계약 (design/07, SRV-67): AI 는 자유 텍스트가 아니라 허용된 행동·대상·인자의 스키마로만 제안하고,
//! 서버가 스키마 → 규칙 → 버전·중복 순으로 검증한 뒤에만 확정한다. 이 타입은 워커가 명령 큐로 제출하는 모양이다.

use living_world_rules::chief::ChiefAction;
use serde::{Deserialize, Serialize};

use super::AiLayer;

/// 제안 한 건의 봉투. `proposal_id` 가 멱등 키라 같은 제안을 두 번 제출해도 한 번만 평가된다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProposalEnvelope {
    pub proposal_id: String,
    pub layer: AiLayer,
    /// 제안한 쪽: Chief 면 세력 ID, World 면 `world`.
    pub proposer: String,
    /// 제안을 만들 때 본 월드 상태 버전. 너무 낡으면 거부한다.
    pub based_on_version: u64,
    pub body: ProposalBody,
}

/// 계층별 제안 본문. 새 종류는 서버가 허용 목록에 더할 때만 늘어난다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum ProposalBody {
    /// 세력 Chief 의 행동 하나 (정찰·공격·보급·협상·대기).
    Chief { action: ChiefAction },
    /// World AI 의 사건 시작: 기존 템플릿 안의 선택과 인자 조정만 (D-107 A).
    World {
        template_id: String,
        region_id: String,
        #[serde(default)]
        factions: Vec<String>,
    },
}

/// 제안을 거부한 이유. `code()` 가 `proposal_decided.reject_reason` 에 들어간다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RejectReason {
    /// 응답이 스키마와 맞지 않았다 (형식 오류·모르는 필드).
    SchemaInvalid,
    /// 제안한 계층과 본문의 종류가 맞지 않는다.
    LayerMismatch,
    /// 제안을 만든 뒤 월드가 너무 많이 바뀌었다.
    StaleVersion,
    /// 이미 평가한 제안 ID 다.
    Duplicate,
    UnknownProposer,
    UnknownTemplate,
    UnknownRegion,
    UnknownFaction,
    /// 자원 부족·외교 상태·자기 대상 등 Chief 규칙 위반.
    ChiefRule,
    /// 동시 사건 수·지역 점유·시작 지역 보호·쿨다운 위반.
    EventRule,
    /// 이 세력은 AI Chief 가 꺼져 있다 (`ai_chief` 플래그, D-107).
    NotEnabled,
    /// World AI 가 연 사건이 게임 하루 콘텐츠 예산을 넘었다 (SRV-69).
    ContentBudget,
}

impl RejectReason {
    /// 로그·`proposal_decided` 에 쓰는 안정된 코드.
    pub fn code(self) -> &'static str {
        match self {
            RejectReason::SchemaInvalid => "schema_invalid",
            RejectReason::LayerMismatch => "layer_mismatch",
            RejectReason::StaleVersion => "stale_version",
            RejectReason::Duplicate => "duplicate",
            RejectReason::UnknownProposer => "unknown_proposer",
            RejectReason::UnknownTemplate => "unknown_template",
            RejectReason::UnknownRegion => "unknown_region",
            RejectReason::UnknownFaction => "unknown_faction",
            RejectReason::ChiefRule => "chief_rule",
            RejectReason::EventRule => "event_rule",
            RejectReason::NotEnabled => "not_enabled",
            RejectReason::ContentBudget => "content_budget",
        }
    }
}
