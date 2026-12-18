//! AI 제안 검토 큐의 레코드 (SRV-179). 포트는 `ProposalReviewStore`, 구현은 메모리·PostgreSQL.
//! 본문(`payload`)은 `protocol::ProposalEnvelope` 의 JSON 이다: 저장소는 내용을 검증하지 않고, 검증은 엔진의 제안 검증 경로 하나뿐이다.

use living_world_protocol::{ReviewAction, ReviewStatus};
use serde_json::Value;

/// 큐에 넣을 제안.
#[derive(Debug, Clone, PartialEq)]
pub struct NewReview {
    pub world_id: String,
    /// 제안 봉투의 `proposal_id`. 같은 월드에서 한 번만 들어간다.
    pub proposal_id: String,
    /// 계층 이름 (`world`·`chief`·`individual`).
    pub layer: String,
    pub payload: Value,
}

/// 큐 항목.
#[derive(Debug, Clone, PartialEq)]
pub struct ReviewRecord {
    pub id: u64,
    pub proposal_id: String,
    pub layer: String,
    pub payload: Value,
    pub status: ReviewStatus,
    pub created_ms: u64,
    pub decided_ms: Option<u64>,
    pub note: Option<String>,
}

/// 감사 기록 한 줄.
#[derive(Debug, Clone, PartialEq)]
pub struct ReviewAuditRecord {
    pub action: ReviewAction,
    pub at_ms: u64,
    pub before: Option<Value>,
    pub after: Option<Value>,
    pub note: Option<String>,
}

/// 상태 전이 한 번: `from` 상태일 때만 일어나고, 감사 기록 한 줄이 같이 남는다.
#[derive(Debug, Clone, PartialEq)]
pub struct ReviewTransition {
    pub from: ReviewStatus,
    pub to: ReviewStatus,
    pub action: ReviewAction,
    /// 있으면 본문을 바꾼다 (수정). 감사 기록에 수정 전·후가 남는다.
    pub payload: Option<Value>,
    pub note: Option<String>,
}

/// 본문 수정 말고 상태만 바꾸는 전이에서 `ReviewTransition` 을 만든다.
impl ReviewTransition {
    pub fn new(from: ReviewStatus, to: ReviewStatus, action: ReviewAction) -> ReviewTransition {
        ReviewTransition {
            from,
            to,
            action,
            payload: None,
            note: None,
        }
    }

    pub fn with_note(mut self, note: Option<String>) -> ReviewTransition {
        self.note = note;
        self
    }

    pub fn with_payload(mut self, payload: Value) -> ReviewTransition {
        self.payload = Some(payload);
        self
    }
}

/// `submit` 결과.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReviewSubmitted {
    Queued(u64),
    /// 같은 제안 ID 가 이미 있어 아무것도 넣지 않았다.
    Duplicate(u64),
}

/// `transition` 결과.
#[derive(Debug, Clone, PartialEq)]
pub enum ReviewChange {
    Changed(ReviewRecord),
    /// 그런 항목이 없다.
    Missing,
    /// 항목이 `from` 상태가 아니다 (이미 결정했거나 다른 요청이 먼저 처리했다). 바뀐 것은 없다.
    WrongStatus(ReviewStatus),
}
