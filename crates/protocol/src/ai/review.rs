//! AI 제안 검토 큐 계약 (SRV-179, D-110·D-111·D-194): 제안은 큐에 쌓이고 관리자가 승인·거부·수정한 뒤에만 서버가 다시 검증해 적용한다.
//! 관리자 API(`/admin/proposals*`) 의 응답 모양이다. 일반 클라이언트에는 보이지 않는다.

use serde::{Deserialize, Serialize};

use super::{AiLayer, ProposalDecided, ProposalEnvelope};

/// 검토 큐 항목의 상태. `pending` 만 승인·거부·수정할 수 있다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReviewStatus {
    /// 검토 대기. 어떤 상태에도 반영되지 않았다.
    Pending,
    /// 승인을 받아 적용 검증 중 (순간 상태. 서버가 멈추면 여기 남을 수 있다).
    Approved,
    /// 승인 뒤 서버가 다시 검증해 적용했다.
    Applied,
    /// 관리자가 거부했다.
    Rejected,
    /// 승인했지만 다시 검증에서 걸러져 적용하지 않았다 (`note` 에 사유 코드).
    Invalid,
}

impl ReviewStatus {
    /// 열 값·질의 값.
    pub fn as_str(self) -> &'static str {
        match self {
            ReviewStatus::Pending => "pending",
            ReviewStatus::Approved => "approved",
            ReviewStatus::Applied => "applied",
            ReviewStatus::Rejected => "rejected",
            ReviewStatus::Invalid => "invalid",
        }
    }

    /// 열 값·질의 값에서.
    pub fn parse(value: &str) -> Option<ReviewStatus> {
        match value {
            "pending" => Some(ReviewStatus::Pending),
            "approved" => Some(ReviewStatus::Approved),
            "applied" => Some(ReviewStatus::Applied),
            "rejected" => Some(ReviewStatus::Rejected),
            "invalid" => Some(ReviewStatus::Invalid),
            _ => None,
        }
    }
}

/// 감사 기록의 행동.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReviewAction {
    /// 큐에 들어왔다.
    Submitted,
    /// 관리자가 본문을 고쳤다.
    Edited,
    /// 관리자가 승인했다.
    Approved,
    /// 관리자가 거부했다.
    Rejected,
    /// 승인 뒤 재검증을 통과해 적용했다.
    Applied,
    /// 승인 뒤 재검증에서 걸러졌다.
    Invalid,
}

impl ReviewAction {
    /// 열 값.
    pub fn as_str(self) -> &'static str {
        match self {
            ReviewAction::Submitted => "submitted",
            ReviewAction::Edited => "edited",
            ReviewAction::Approved => "approved",
            ReviewAction::Rejected => "rejected",
            ReviewAction::Applied => "applied",
            ReviewAction::Invalid => "invalid",
        }
    }

    /// 열 값에서.
    pub fn parse(value: &str) -> Option<ReviewAction> {
        match value {
            "submitted" => Some(ReviewAction::Submitted),
            "edited" => Some(ReviewAction::Edited),
            "approved" => Some(ReviewAction::Approved),
            "rejected" => Some(ReviewAction::Rejected),
            "applied" => Some(ReviewAction::Applied),
            "invalid" => Some(ReviewAction::Invalid),
            _ => None,
        }
    }
}

/// 큐 항목 하나 (`GET /admin/proposals`·결정 응답).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewItem {
    pub id: u64,
    pub status: ReviewStatus,
    pub layer: AiLayer,
    /// 제안 본문. 수정하면 고친 값이다.
    pub proposal: ProposalEnvelope,
    /// 큐에 들어온 시각 (서버 Unix ms).
    pub created_ms: u64,
    /// 마지막 결정 시각. 대기 중이면 없다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decided_ms: Option<u64>,
    /// 거부 사유 메모, 재검증에서 걸러진 사유 코드(`status = invalid`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// 감사 기록 한 줄: 결정마다 하나씩 남고 지워지지 않는다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewAuditEntry {
    pub action: ReviewAction,
    pub at_ms: u64,
    /// 수정 전 본문 (`edited` 만).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<ProposalEnvelope>,
    /// 수정 후 본문 (`submitted`·`edited`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<ProposalEnvelope>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// `GET /admin/proposals` 응답: 오래된 것부터.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewList {
    pub items: Vec<ReviewItem>,
}

/// `GET /admin/proposals/{id}` 응답: 항목과 감사 기록(시간순).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewDetail {
    #[serde(flatten)]
    pub item: ReviewItem,
    pub audit: Vec<ReviewAuditEntry>,
}

/// `PUT /admin/proposals/{id}` 요청: 본문을 통째로 바꾼다 (`proposal_id` 는 같아야 한다).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewEdit {
    pub proposal: ProposalEnvelope,
    #[serde(default)]
    pub note: Option<String>,
}

/// `POST /admin/proposals/{id}/reject` 요청.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewReject {
    #[serde(default)]
    pub note: Option<String>,
}

/// `POST /admin/proposals/{id}/approve` 응답: 갱신된 항목과 재검증 결과(`proposal_decided` 와 같은 모양).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewApproved {
    #[serde(flatten)]
    pub item: ReviewItem,
    pub decision: ProposalDecided,
}
