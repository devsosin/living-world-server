//! `/admin/proposals*` 핸들러 (SRV-179): AI 제안 검토 큐의 목록·상세·수정·승인·거부.
//! 승인한 제안은 엔진의 제안 검증 경로(`evaluate_approved_proposal` → `evaluate_in`)를 그대로 타서 다시 검증·적용된다. 이 모듈은 검증 규칙을 갖지 않는다.
//! 모든 결정은 저장소 전이 한 번(= 감사 기록 한 줄)이다.

use axum::Json;
use axum::extract::{Path, Query, State};
use living_world_protocol::{
    AiLayer, ProposalEnvelope, ReviewAction, ReviewApproved, ReviewAuditEntry, ReviewDetail,
    ReviewEdit, ReviewItem, ReviewList, ReviewReject, ReviewStatus,
};
use living_world_storage::{ReviewAuditRecord, ReviewChange, ReviewRecord, ReviewTransition};
use serde::Deserialize;

use super::AdminError;
use crate::app::AppState;
use crate::world::{DEV_WORLD_ID, WorldError, evaluate_approved_proposal};

/// 목록 한 번에 돌려주는 최대 개수 (기본값도 같다).
const LIST_LIMIT: u32 = 200;

#[derive(Debug, Deserialize)]
pub(super) struct ListQuery {
    /// `pending`·`approved`·`applied`·`rejected`·`invalid`. 없으면 전부.
    status: Option<String>,
    limit: Option<u32>,
}

pub(super) async fn list(
    State(app): State<AppState>,
    Query(query): Query<ListQuery>,
) -> Result<Json<ReviewList>, AdminError> {
    let status = match query.status.as_deref() {
        None => None,
        Some(name) => Some(ReviewStatus::parse(name).ok_or(AdminError::BadRequest("bad_status"))?),
    };
    let limit = query.limit.unwrap_or(LIST_LIMIT).min(LIST_LIMIT);
    let records = app
        .reviews()
        .list_reviews(DEV_WORLD_ID, status, limit)
        .await
        .map_err(|_| AdminError::Unavailable)?;
    let items = records.iter().map(item).collect::<Result<_, _>>()?;
    Ok(Json(ReviewList { items }))
}

pub(super) async fn detail(
    State(app): State<AppState>,
    Path(id): Path<u64>,
) -> Result<Json<ReviewDetail>, AdminError> {
    let record = existing(&app, id).await?;
    let audit = app
        .reviews()
        .review_audit(DEV_WORLD_ID, id)
        .await
        .map_err(|_| AdminError::Unavailable)?;
    Ok(Json(ReviewDetail {
        item: item(&record)?,
        audit: audit.iter().map(audit_entry).collect::<Result<_, _>>()?,
    }))
}

/// 본문을 고친다. 제안 ID·계층은 바꿀 수 없다. 형식(스키마)은 여기서 읽을 때 걸러지고, 규칙 검증은 승인할 때 한 번 한다.
pub(super) async fn edit(
    State(app): State<AppState>,
    Path(id): Path<u64>,
    Json(edit): Json<ReviewEdit>,
) -> Result<Json<ReviewItem>, AdminError> {
    let record = existing(&app, id).await?;
    if edit.proposal.proposal_id != record.proposal_id {
        return Err(AdminError::BadRequest("proposal_id_changed"));
    }
    if edit.proposal.layer.as_str() != record.layer {
        return Err(AdminError::BadRequest("layer_changed"));
    }
    let payload = serde_json::to_value(&edit.proposal).map_err(|_| AdminError::Unavailable)?;
    let transition = ReviewTransition::new(
        ReviewStatus::Pending,
        ReviewStatus::Pending,
        ReviewAction::Edited,
    )
    .with_payload(payload)
    .with_note(edit.note);
    let changed = transition_to(&app, id, transition).await?;
    Ok(Json(item(&changed)?))
}

pub(super) async fn reject(
    State(app): State<AppState>,
    Path(id): Path<u64>,
    body: Option<Json<ReviewReject>>,
) -> Result<Json<ReviewItem>, AdminError> {
    let note = body.and_then(|Json(body)| body.note);
    let transition = ReviewTransition::new(
        ReviewStatus::Pending,
        ReviewStatus::Rejected,
        ReviewAction::Rejected,
    )
    .with_note(note);
    let changed = transition_to(&app, id, transition).await?;
    Ok(Json(item(&changed)?))
}

/// 승인: 먼저 `pending → approved` 를 원자적으로 잡아 두 번 적용을 막고, 엔진의 제안 검증 경로로 다시 검증·적용한 뒤 `applied` 또는 `invalid` 로 끝낸다.
/// 다시 검증에서 걸러져도 HTTP 는 200 이고 `status: invalid` 와 `decision.reject_reason` 으로 알린다. 월드 액터가 멈췄으면 503 이고 항목은 `invalid`(`world_unavailable`)로 끝난다.
pub(super) async fn approve(
    State(app): State<AppState>,
    Path(id): Path<u64>,
) -> Result<Json<ReviewApproved>, AdminError> {
    let claim = ReviewTransition::new(
        ReviewStatus::Pending,
        ReviewStatus::Approved,
        ReviewAction::Approved,
    );
    let approved = transition_to(&app, id, claim).await?;
    let envelope = envelope(&approved)?;
    let store = app
        .world(DEV_WORLD_ID)
        .map_err(|_| AdminError::Unavailable)?;
    let decision = match evaluate_approved_proposal(store, app.clock(), envelope).await {
        Ok(decision) => decision,
        Err(WorldError::Unavailable | WorldError::NotFound(_) | WorldError::Rejected(_)) => {
            let note = Some("world_unavailable".to_owned());
            settle(&app, id, ReviewStatus::Invalid, ReviewAction::Invalid, note).await?;
            return Err(AdminError::Unavailable);
        }
    };
    let settled = if decision.accepted {
        settle(&app, id, ReviewStatus::Applied, ReviewAction::Applied, None).await?
    } else {
        let note = decision.reject_reason.clone();
        settle(&app, id, ReviewStatus::Invalid, ReviewAction::Invalid, note).await?
    };
    Ok(Json(ReviewApproved {
        item: item(&settled)?,
        decision,
    }))
}

async fn settle(
    app: &AppState,
    id: u64,
    to: ReviewStatus,
    action: ReviewAction,
    note: Option<String>,
) -> Result<ReviewRecord, AdminError> {
    let transition = ReviewTransition::new(ReviewStatus::Approved, to, action).with_note(note);
    transition_to(app, id, transition).await
}

/// 전이를 한 번 하고 결과를 응답 오류로 옮긴다.
async fn transition_to(
    app: &AppState,
    id: u64,
    transition: ReviewTransition,
) -> Result<ReviewRecord, AdminError> {
    let now_ms = app.clock().now().server_time_ms;
    let change = app
        .reviews()
        .transition_review(DEV_WORLD_ID, id, transition, now_ms)
        .await
        .map_err(|_| AdminError::Unavailable)?;
    match change {
        ReviewChange::Changed(record) => Ok(record),
        ReviewChange::Missing => Err(AdminError::NotFound),
        ReviewChange::WrongStatus(_) => Err(AdminError::Conflict("not_pending")),
    }
}

async fn existing(app: &AppState, id: u64) -> Result<ReviewRecord, AdminError> {
    app.reviews()
        .review(DEV_WORLD_ID, id)
        .await
        .map_err(|_| AdminError::Unavailable)?
        .ok_or(AdminError::NotFound)
}

/// 저장된 본문을 제안 봉투로 읽는다. 깨졌으면 서버 오류다 (저장 전에 같은 타입으로 썼다).
fn envelope(record: &ReviewRecord) -> Result<ProposalEnvelope, AdminError> {
    serde_json::from_value(record.payload.clone()).map_err(|error| {
        tracing::error!(%error, id = record.id, "검토 큐 본문이 제안 형식이 아니다");
        AdminError::Unavailable
    })
}

fn item(record: &ReviewRecord) -> Result<ReviewItem, AdminError> {
    Ok(ReviewItem {
        id: record.id,
        status: record.status,
        layer: AiLayer::parse(&record.layer).ok_or(AdminError::Unavailable)?,
        proposal: envelope(record)?,
        created_ms: record.created_ms,
        decided_ms: record.decided_ms,
        note: record.note.clone(),
    })
}

fn audit_entry(record: &ReviewAuditRecord) -> Result<ReviewAuditEntry, AdminError> {
    let parse = |value: &Option<serde_json::Value>| {
        value
            .as_ref()
            .map(|value| serde_json::from_value(value.clone()))
            .transpose()
            .map_err(|_| AdminError::Unavailable)
    };
    Ok(ReviewAuditEntry {
        action: record.action,
        at_ms: record.at_ms,
        before: parse(&record.before)?,
        after: parse(&record.after)?,
        note: record.note.clone(),
    })
}
