//! 메모리 검토 큐: PostgreSQL 구현과 같은 규칙(제안 ID 멱등·`from` 상태에서만 전이·전이마다 감사 기록)을 지키는 시험·단일 프로세스용.

use std::sync::{Mutex, PoisonError};

use async_trait::async_trait;
use living_world_protocol::{ReviewAction, ReviewStatus};

use crate::error::StorageError;
use crate::port::ProposalReviewStore;
use crate::review::{
    NewReview, ReviewAuditRecord, ReviewChange, ReviewRecord, ReviewSubmitted, ReviewTransition,
};

/// 월드별 검토 큐. 항목은 ID 순으로 쌓이고 ID 는 1부터다.
#[derive(Debug, Default)]
pub struct MemoryReviews {
    inner: Mutex<Inner>,
}

impl MemoryReviews {
    pub fn new() -> MemoryReviews {
        MemoryReviews::default()
    }
}

#[async_trait]
impl ProposalReviewStore for MemoryReviews {
    async fn submit_review(
        &self,
        review: NewReview,
        now_ms: u64,
    ) -> Result<ReviewSubmitted, StorageError> {
        let mut inner = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(row) = inner.rows.iter().find(|row| {
            row.world_id == review.world_id && row.record.proposal_id == review.proposal_id
        }) {
            return Ok(ReviewSubmitted::Duplicate(row.record.id));
        }
        let id = u64::try_from(inner.rows.len()).unwrap_or(u64::MAX) + 1;
        let audit = ReviewAuditRecord {
            action: ReviewAction::Submitted,
            at_ms: now_ms,
            before: None,
            after: Some(review.payload.clone()),
            note: None,
        };
        inner.rows.push(Row {
            world_id: review.world_id,
            record: ReviewRecord {
                id,
                proposal_id: review.proposal_id,
                layer: review.layer,
                payload: review.payload,
                status: ReviewStatus::Pending,
                created_ms: now_ms,
                decided_ms: None,
                note: None,
            },
            audit: vec![audit],
        });
        Ok(ReviewSubmitted::Queued(id))
    }

    async fn list_reviews(
        &self,
        world_id: &str,
        status: Option<ReviewStatus>,
        limit: u32,
    ) -> Result<Vec<ReviewRecord>, StorageError> {
        let inner = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(inner
            .rows
            .iter()
            .filter(|row| row.world_id == world_id)
            .filter(|row| status.is_none_or(|status| row.record.status == status))
            .take(usize::try_from(limit).unwrap_or(usize::MAX))
            .map(|row| row.record.clone())
            .collect())
    }

    async fn review(&self, world_id: &str, id: u64) -> Result<Option<ReviewRecord>, StorageError> {
        let mut inner = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(inner.find(world_id, id).map(|row| row.record.clone()))
    }

    async fn review_audit(
        &self,
        world_id: &str,
        id: u64,
    ) -> Result<Vec<ReviewAuditRecord>, StorageError> {
        let mut inner = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(inner
            .find(world_id, id)
            .map(|row| row.audit.clone())
            .unwrap_or_default())
    }

    async fn transition_review(
        &self,
        world_id: &str,
        id: u64,
        transition: ReviewTransition,
        now_ms: u64,
    ) -> Result<ReviewChange, StorageError> {
        let mut inner = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(row) = inner.find(world_id, id) else {
            return Ok(ReviewChange::Missing);
        };
        if row.record.status != transition.from {
            return Ok(ReviewChange::WrongStatus(row.record.status));
        }
        let before = transition
            .payload
            .as_ref()
            .map(|_| row.record.payload.clone());
        if let Some(payload) = &transition.payload {
            row.record.payload = payload.clone();
        }
        row.record.status = transition.to;
        row.record.decided_ms = Some(now_ms);
        row.record.note = transition.note.clone();
        row.audit.push(ReviewAuditRecord {
            action: transition.action,
            at_ms: now_ms,
            before,
            after: transition.payload,
            note: transition.note,
        });
        Ok(ReviewChange::Changed(row.record.clone()))
    }
}

#[derive(Debug, Default)]
struct Inner {
    rows: Vec<Row>,
}

impl Inner {
    fn find(&mut self, world_id: &str, id: u64) -> Option<&mut Row> {
        self.rows
            .iter_mut()
            .find(|row| row.world_id == world_id && row.record.id == id)
    }
}

#[derive(Debug)]
struct Row {
    world_id: String,
    record: ReviewRecord,
    audit: Vec<ReviewAuditRecord>,
}
