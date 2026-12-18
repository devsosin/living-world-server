//! AI 제안 검토 큐 저장소 시험 (SRV-179): 같은 시나리오를 메모리 구현과 PostgreSQL(`#[ignore]`)에 돌린다.
#![allow(clippy::unwrap_used)]

use living_world_protocol::{ReviewAction, ReviewStatus};
use living_world_storage::{
    MemoryReviews, NewReview, PgStorage, ProposalReviewStore, ReviewChange, ReviewSubmitted,
    ReviewTransition,
};
use serde_json::json;
use sqlx::PgPool;

fn new(world: &str, proposal_id: &str) -> NewReview {
    NewReview {
        world_id: world.into(),
        proposal_id: proposal_id.into(),
        layer: "world".into(),
        payload: json!({ "proposal_id": proposal_id, "v": 1 }),
    }
}

fn approve() -> ReviewTransition {
    ReviewTransition::new(
        ReviewStatus::Pending,
        ReviewStatus::Approved,
        ReviewAction::Approved,
    )
}

async fn scenario(store: &dyn ProposalReviewStore) {
    let ReviewSubmitted::Queued(id) = store.submit_review(new("w", "p1"), 10).await.unwrap() else {
        panic!("처음은 새로 들어간다");
    };
    // 같은 제안 ID 는 한 번만, 월드가 다르면 따로.
    assert_eq!(
        store.submit_review(new("w", "p1"), 11).await.unwrap(),
        ReviewSubmitted::Duplicate(id)
    );
    assert!(matches!(
        store.submit_review(new("other", "p1"), 12).await.unwrap(),
        ReviewSubmitted::Queued(_)
    ));

    let pending = store
        .list_reviews("w", Some(ReviewStatus::Pending), 10)
        .await
        .unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].status, ReviewStatus::Pending);
    assert_eq!(pending[0].created_ms, 10);

    // 수정은 대기 상태에서만, 수정 전·후가 감사 기록에 남는다.
    let edit = ReviewTransition::new(
        ReviewStatus::Pending,
        ReviewStatus::Pending,
        ReviewAction::Edited,
    )
    .with_payload(json!({ "proposal_id": "p1", "v": 2 }))
    .with_note(Some("고침".into()));
    let ReviewChange::Changed(edited) = store.transition_review("w", id, edit, 20).await.unwrap()
    else {
        panic!("수정된다");
    };
    assert_eq!(edited.payload["v"], 2);
    assert_eq!(edited.status, ReviewStatus::Pending);

    // 다른 월드의 항목은 보이지 않는다.
    assert_eq!(
        store
            .transition_review("nope", id, approve(), 25)
            .await
            .unwrap(),
        ReviewChange::Missing
    );

    // 승인은 한 번만: 두 번째는 상태가 달라 아무것도 바꾸지 않는다.
    assert!(matches!(
        store
            .transition_review("w", id, approve(), 30)
            .await
            .unwrap(),
        ReviewChange::Changed(_)
    ));
    assert_eq!(
        store
            .transition_review("w", id, approve(), 31)
            .await
            .unwrap(),
        ReviewChange::WrongStatus(ReviewStatus::Approved)
    );
    let applied = ReviewTransition::new(
        ReviewStatus::Approved,
        ReviewStatus::Applied,
        ReviewAction::Applied,
    );
    let ReviewChange::Changed(done) = store.transition_review("w", id, applied, 40).await.unwrap()
    else {
        panic!("적용된다");
    };
    assert_eq!(done.status, ReviewStatus::Applied);
    assert_eq!(done.decided_ms, Some(40));
    // 끝난 항목은 더 고칠 수 없다.
    let late_edit = ReviewTransition::new(
        ReviewStatus::Pending,
        ReviewStatus::Pending,
        ReviewAction::Edited,
    )
    .with_payload(json!({}));
    assert_eq!(
        store
            .transition_review("w", id, late_edit, 50)
            .await
            .unwrap(),
        ReviewChange::WrongStatus(ReviewStatus::Applied)
    );

    assert_audit(store, id).await;
}

async fn assert_audit(store: &dyn ProposalReviewStore, id: u64) {
    let audit = store.review_audit("w", id).await.unwrap();
    let actions: Vec<_> = audit.iter().map(|entry| entry.action).collect();
    assert_eq!(
        actions,
        [
            ReviewAction::Submitted,
            ReviewAction::Edited,
            ReviewAction::Approved,
            ReviewAction::Applied
        ]
    );
    assert_eq!(audit[0].after.as_ref().unwrap()["v"], 1);
    assert_eq!(audit[1].before.as_ref().unwrap()["v"], 1);
    assert_eq!(audit[1].after.as_ref().unwrap()["v"], 2);
    assert_eq!(audit[1].note.as_deref(), Some("고침"));
    assert!(store.review_audit("nope", id).await.unwrap().is_empty());

    assert!(
        store
            .list_reviews("w", Some(ReviewStatus::Pending), 10)
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(store.list_reviews("w", None, 10).await.unwrap().len(), 1);
}

#[tokio::test]
async fn memory_review_queue_follows_the_state_machine() {
    scenario(&MemoryReviews::new()).await;
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "PostgreSQL 이 필요하다 (scripts/verify-db.sh)"]
async fn postgres_review_queue_follows_the_state_machine(pool: PgPool) {
    scenario(&PgStorage::from_pool(pool)).await;
}
