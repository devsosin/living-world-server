//! PHASE 3 AI 계약 (design/15 "PHASE 3 계약", SRV-166): AI 상태, 연출 서술, 제안 기록.
//!
//! 모두 선택 필드·새 경로라 `PROTOCOL_VERSION` 은 그대로다. 필드가 없으면 클라이언트는 "AI 없음" 으로 본다.
//! 키·공급자 이름은 어떤 응답에도 들어가지 않는다.

mod proposal;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::dialogue::LineSource;
use crate::version::EventSeq;

pub use proposal::{ProposalBody, ProposalEnvelope, RejectReason};

/// AI 모드 (`AI_MODE`, D-102·D-115). 클라이언트는 모르는 문자열도 그대로 보여 준다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AiMode {
    /// AI 를 부르지 않고 규칙·템플릿만 쓴다 (기본).
    #[default]
    Off,
    /// 결정적 `MockLlm`.
    Mock,
    /// 실호출을 스냅샷으로 저장한다 (손으로만 켠다).
    Record,
    /// 저장된 스냅샷만 재생한다 (실호출 없음).
    Replay,
    /// 실공급자.
    Live,
}

/// 스냅샷 `ai`: AI 가 어떤 상태인가.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiView {
    pub mode: AiMode,
    /// 서킷 차단 중이거나 예산이 바닥났다.
    pub degraded: bool,
}

/// AI 계층. 계측 키(`by_layer`)이자 제안 기록의 `layer`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AiLayer {
    World,
    Chief,
    Individual,
}

impl AiLayer {
    /// 계측 응답이 항상 싣는 세 계층.
    pub const ALL: [AiLayer; 3] = [AiLayer::World, AiLayer::Chief, AiLayer::Individual];
}

/// 서킷 차단기 상태.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Breaker {
    Closed,
    Open,
}

/// 토큰 예산 (월드별 24시간 창).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiBudget {
    pub used: u64,
    pub limit: u64,
}

/// 계층별 계측.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct LayerStats {
    pub calls: u64,
    pub tokens_in: u64,
    pub tokens_out: u64,
    pub fallbacks: u64,
    /// 호출이 없으면 0.
    pub p95_ms: u64,
}

/// `GET /api/ai/status` 응답 (읽기 전용, 운영·개발용, 인증 없음). `by_layer` 는 호출이 없어도 세 계층을 모두 0 으로 싣는다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiStatus {
    pub mode: AiMode,
    pub breaker: Breaker,
    pub budget: AiBudget,
    pub by_layer: BTreeMap<AiLayer, LayerStats>,
}

/// 이벤트 선택 필드 `staging`: 연출 서술. 사실 필드(`kind`·`payload`)와 별개이고, AI 가 늦거나 실패하면 `template` 으로 채운다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventStaging {
    pub text: String,
    pub source: LineSource,
}

/// 이미 기록된 이벤트에 AI 연출 서술을 입히라는 제안 (ai-worker → world-engine 명령 `staging`, SRV-71).
/// 엔진이 이벤트가 아직 템플릿 서술인지, 서술이 사실(`text`)을 바꾸지 않는지 다시 검증한 뒤에만 반영한다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StagingProposal {
    pub event_seq: EventSeq,
    pub text: String,
}

/// 제안 기록의 결정 주체.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DecisionSource {
    /// AI 제안이 채택되거나 거부되었다.
    Ai,
    /// AI 제안이 없거나 거부되어 규칙 정책이 정했다.
    Policy,
}

/// 서버 전용 기록 `proposal_decided` (D-108). 클라이언트 구독·이벤트 조회 대상이 아니라 `EventBody` 에 넣지 않는다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProposalDecided {
    pub layer: AiLayer,
    /// 제안자 (세력 ID·`world` 등).
    pub proposer: String,
    pub accepted: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reject_reason: Option<String>,
    pub source: DecisionSource,
}

#[cfg(test)]
mod tests;
