//! PHASE 3 AI 계약 (design/15 "PHASE 3 계약", SRV-166): AI 상태, 연출 서술, 제안 기록.
//!
//! 모두 선택 필드·새 경로라 `PROTOCOL_VERSION` 은 그대로다. 필드가 없으면 클라이언트는 "AI 없음" 으로 본다.
//! 키 값은 어떤 응답에도 들어가지 않는다 (공급자별 "키가 있는가" 는 `AiStatus.providers`, 마지막 인증 결과는 `provider_auth` 에 싣는다).

mod proposal;
mod review;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::dialogue::LineSource;
use crate::version::EventSeq;

pub use proposal::{ProposalBody, ProposalEnvelope, RejectReason};
pub use review::{
    ReviewAction, ReviewApproved, ReviewAuditEntry, ReviewDetail, ReviewEdit, ReviewItem,
    ReviewList, ReviewReject, ReviewStatus,
};

/// 워커 보고가 이 시간(ms)보다 오래되면 낡은 것으로 본다.
pub const WORKER_STALE_MS: u64 = 30_000;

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

    /// 열·질의에 쓰는 이름 (serde 이름과 같다).
    pub fn as_str(self) -> &'static str {
        match self {
            AiLayer::World => "world",
            AiLayer::Chief => "chief",
            AiLayer::Individual => "individual",
        }
    }

    /// 이름에서.
    pub fn parse(value: &str) -> Option<AiLayer> {
        AiLayer::ALL
            .into_iter()
            .find(|layer| layer.as_str() == value)
    }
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
    /// 오늘(UTC) 누적 사용량 (D-118). 저장소가 있으면 재시작·다른 프로세스 호출까지 포함한다.
    #[serde(default)]
    pub today: UsageTotals,
    /// 이번 달(UTC) 누적 사용량 (월간 요약).
    #[serde(default)]
    pub month: UsageTotals,
}

/// 사용량 합계 (일·월 집계 한 칸). `cost_micro_usd` 는 호출 당시 단가로 계산해 쌓은 값이라 단가가 바뀌어도 과거는 변하지 않는다.
/// `replay`·`mock` 호출은 비용 0 으로 `simulated_calls` 에 센다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct UsageTotals {
    pub calls: u64,
    pub errors: u64,
    pub fallbacks: u64,
    pub tokens_in: u64,
    pub tokens_out: u64,
    /// 실호출(live) 비용, micro-USD (1e-6 달러).
    pub cost_micro_usd: u64,
    /// 단가가 없어 비용이 빠진 live 호출 수.
    pub unpriced_calls: u64,
    /// replay·mock 호출 수.
    pub simulated_calls: u64,
    /// 호출 지연 합계(ms): 평균 = `latency_ms_sum / calls`.
    pub latency_ms_sum: u64,
    /// 가장 느린 호출(ms).
    pub latency_ms_max: u64,
}

impl UsageTotals {
    /// 다른 합계를 더한다 (지연 최댓값은 큰 쪽).
    pub fn add(&mut self, other: &UsageTotals) {
        self.calls += other.calls;
        self.errors += other.errors;
        self.fallbacks += other.fallbacks;
        self.tokens_in += other.tokens_in;
        self.tokens_out += other.tokens_out;
        self.cost_micro_usd += other.cost_micro_usd;
        self.unpriced_calls += other.unpriced_calls;
        self.simulated_calls += other.simulated_calls;
        self.latency_ms_sum += other.latency_ms_sum;
        self.latency_ms_max = self.latency_ms_max.max(other.latency_ms_max);
    }
}

/// 일별 사용량 한 행: (날짜, 계층, 공급자, 모델, 모드)별 합계. 저장소 `ai_usage_daily` 와 같은 모양.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiUsageRow {
    /// `YYYY-MM-DD` (UTC, 서버 시간 배속과 무관한 실제 날짜).
    pub day: String,
    pub layer: AiLayer,
    /// 폴백·실패로 모르면 빈 문자열.
    pub provider: String,
    pub model: String,
    /// `live`·`replay`·`mock`.
    pub mode: String,
    pub totals: UsageTotals,
}

/// 공급자 키의 마지막 인증 결과 (`GET /api/ai/status`). 키 값은 담지 않는다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderAuth {
    /// 마지막 호출이 인증을 통과했다.
    Ok,
    /// 마지막 호출이 401/403 으로 거부됐다 (키가 만료·폐기됐을 수 있다).
    Rejected,
    /// 아직 그 공급자를 호출한 적이 없다.
    #[default]
    Unknown,
}

/// `GET /api/ai/status` 응답 (읽기 전용, 운영·개발용, 인증 없음). `by_layer` 는 호출이 없어도 세 계층을 모두 0 으로 싣는다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiStatus {
    pub mode: AiMode,
    pub breaker: Breaker,
    pub budget: AiBudget,
    pub by_layer: BTreeMap<AiLayer, LayerStats>,
    /// 공급자별 "키가 있는가" (키 값은 아니다). ai-worker 가 보고하며 비어 있으면 생략한다.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub providers: BTreeMap<String, bool>,
    /// 공급자별 마지막 인증 결과 (`ok`·`rejected`·`unknown`): 키가 만료돼 거부되면 `rejected` 로 보인다. 키 값은 아니다.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub provider_auth: BTreeMap<String, ProviderAuth>,
    /// 거부된 공급자를 쿨다운 동안 건너뛰는 중이면 공급자 이름 → 다시 시도까지 남은 초. 건너뛰는 공급자가 없으면 생략한다.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub provider_skip: BTreeMap<String, u64>,
    /// ai-worker 보고를 합쳤을 때만 있다 (SRV-345). 보고가 없으면 생략한다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worker: Option<WorkerReport>,
}

impl AiStatus {
    /// ai-worker 가 보고한 상태를 합친다: 호출·토큰·폴백은 더하고 p95 는 큰 쪽, 예산 사용량은 더하고, 차단기는 어느 쪽이든 열려 있으면 열림.
    /// 오늘·이번 달 합계는 이미 DB 집계라 건드리지 않는다. 보고가 낡았으면 값은 합치지 않고 `stale` 만 표시한다.
    pub fn merge_worker(&mut self, worker: &AiStatus, updated_at_ms: u64, now_ms: u64) {
        let stale = now_ms.saturating_sub(updated_at_ms) > WORKER_STALE_MS;
        self.worker = Some(WorkerReport {
            updated_at_ms,
            stale,
        });
        if stale {
            return;
        }
        if worker.breaker == Breaker::Open {
            self.breaker = Breaker::Open;
        }
        self.providers.clone_from(&worker.providers);
        self.provider_auth.clone_from(&worker.provider_auth);
        self.provider_skip.clone_from(&worker.provider_skip);
        self.budget.used += worker.budget.used;
        self.budget.limit = self.budget.limit.max(worker.budget.limit);
        for (layer, theirs) in &worker.by_layer {
            let mine = self.by_layer.entry(*layer).or_default();
            mine.calls += theirs.calls;
            mine.tokens_in += theirs.tokens_in;
            mine.tokens_out += theirs.tokens_out;
            mine.fallbacks += theirs.fallbacks;
            mine.p95_ms = mine.p95_ms.max(theirs.p95_ms);
        }
    }
}

/// 합친 ai-worker 보고의 메타. `stale` 이면 보고가 오래돼 값은 합치지 않았다 (워커가 멈췄거나 꺼짐).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkerReport {
    pub updated_at_ms: u64,
    pub stale: bool,
}

/// `GET /api/ai/usage?month=YYYY-MM` 응답: 월간 사용량 요약 (D-118, 운영용). `rows` 는 달 전체를 (계층, 공급자, 모델, 모드)별로 합친 것이고 `day` 에 달(`YYYY-MM`)을 싣는다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiUsageSummary {
    pub month: String,
    pub by_layer: BTreeMap<AiLayer, UsageTotals>,
    pub rows: Vec<AiUsageRow>,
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
