use std::sync::Arc;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use http_body_util::BodyExt;
use living_world_domain::ids::AccountId;
use living_world_domain::time::GameTime;
use living_world_protocol::{
    AiLayer, ProposalBody, ProposalEnvelope, ReviewAction, ReviewApproved, ReviewDetail,
    ReviewItem, ReviewList, ReviewStatus,
};
use living_world_rules::chief::ChiefAction;
use living_world_storage::{
    AdminAuditStore, CharacterRecord, MemoryReviews, MemoryStorage, NewReview, PersistedWorld,
    ProposalReviewStore, WorldStorage,
};
use serde_json::{Value, json};
use tower::ServiceExt;

use crate::app::{AppState, router};
use crate::clock::FrozenClock;
use crate::world::DEV_WORLD_ID;

const TOKEN: &str = "test-admin-token";

struct Rig {
    app: AppState,
    reviews: Arc<MemoryReviews>,
    faction: String,
}

impl Rig {
    fn envelope(&self, id: &str, version: u64) -> ProposalEnvelope {
        ProposalEnvelope {
            proposal_id: id.into(),
            layer: AiLayer::Chief,
            proposer: self.faction.clone(),
            based_on_version: version,
            body: ProposalBody::Chief {
                action: ChiefAction::Wait,
            },
        }
    }

    async fn queue(&self, envelope: &ProposalEnvelope) -> u64 {
        let review = NewReview {
            world_id: DEV_WORLD_ID.into(),
            proposal_id: envelope.proposal_id.clone(),
            layer: envelope.layer.as_str().into(),
            payload: serde_json::to_value(envelope).unwrap(),
        };
        match self.reviews.submit_review(review, 5).await.unwrap() {
            living_world_storage::ReviewSubmitted::Queued(id) => id,
            other @ living_world_storage::ReviewSubmitted::Duplicate(_) => panic!("{other:?}"),
        }
    }

    async fn call(
        &self,
        method: Method,
        path: &str,
        auth: Option<&str>,
        body: Option<Value>,
    ) -> (StatusCode, Value) {
        let mut request = Request::builder().method(method).uri(path);
        if let Some(auth) = auth {
            request = request.header("authorization", format!("Bearer {auth}"));
        }
        let body = match body {
            Some(value) => {
                request = request.header("content-type", "application/json");
                Body::from(value.to_string())
            }
            None => Body::empty(),
        };
        let response = router(self.app.clone())
            .oneshot(request.body(body).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    /// 월드가 기억하는 캐릭터의 소유 계정.
    async fn owner_of(&self, character: u64) -> Option<AccountId> {
        self.app
            .world(DEV_WORLD_ID)
            .unwrap()
            .run(move |state| state.roster.owner_of(character).cloned())
            .await
            .unwrap()
    }

    async fn admin(&self, method: Method, path: &str, body: Option<Value>) -> (StatusCode, Value) {
        self.call(method, path, Some(TOKEN), body).await
    }

    /// 월드가 지금까지 평가해 기록한 제안 수 (검증·적용이 일어났는가).
    async fn decided(&self) -> usize {
        self.app
            .world(DEV_WORLD_ID)
            .unwrap()
            .run(|state| state.proposals.recent().count())
            .await
            .unwrap()
    }
}

/// AI Chief 를 켠 세력 하나가 있는 월드와, 비어 있는 검토 큐.
async fn rig(token: Option<&str>) -> Rig {
    let clock = Arc::new(FrozenClock::new(GameTime(0)));
    let reviews = Arc::new(MemoryReviews::new());
    let mut app = AppState::playable(clock, Some(1))
        .unwrap()
        .with_reviews(reviews.clone());
    app.set_admin_token(token.map(str::to_owned));
    let faction = app
        .world(DEV_WORLD_ID)
        .unwrap()
        .run(|state| state.politics.factions[0].id.0.clone())
        .await
        .unwrap();
    app.set_ai_chief(vec![faction.clone()]).await.unwrap();
    Rig {
        app,
        reviews,
        faction,
    }
}

#[tokio::test]
async fn admin_routes_do_not_exist_without_a_token() {
    let rig = rig(None).await;
    for path in ["/admin/proposals", "/api/admin/proposals"] {
        let (status, _) = rig.call(Method::GET, path, Some(TOKEN), None).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{path}");
    }
}

#[tokio::test]
async fn admin_routes_need_the_exact_bearer_token() {
    let rig = rig(Some(TOKEN)).await;
    for auth in [None, Some("wrong"), Some("test-admin-tokeN")] {
        let (status, body) = rig.call(Method::GET, "/admin/proposals", auth, None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert_eq!(body["error"], "unauthorized");
        assert!(!body.to_string().contains(TOKEN));
    }
    let (status, _) = rig.admin(Method::GET, "/api/admin/proposals", None).await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn nothing_is_applied_until_approval() {
    let rig = rig(Some(TOKEN)).await;
    let id = rig.queue(&rig.envelope("p1", 0)).await;

    let (status, body) = rig
        .admin(Method::GET, "/admin/proposals?status=pending", None)
        .await;
    assert_eq!(status, StatusCode::OK);
    let list: ReviewList = serde_json::from_value(body).unwrap();
    assert_eq!(list.items.len(), 1);
    assert_eq!(list.items[0].status, ReviewStatus::Pending);
    assert_eq!(rig.decided().await, 0, "대기 중에는 검증도 적용도 없다");

    // 낡은 기준 버전(0)이어도 검토한 사람이 승인하면 지금 버전으로 다시 검증해 적용한다.
    let (status, body) = rig
        .admin(
            Method::POST,
            &format!("/admin/proposals/{id}/approve"),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let approved: ReviewApproved = serde_json::from_value(body).unwrap();
    assert_eq!(approved.item.status, ReviewStatus::Applied);
    assert!(approved.decision.accepted);
    assert_eq!(rig.decided().await, 1);

    // 두 번째 승인·거부는 충돌이고 월드는 다시 평가되지 않는다.
    for action in ["approve", "reject"] {
        let (status, body) = rig
            .admin(
                Method::POST,
                &format!("/admin/proposals/{id}/{action}"),
                None,
            )
            .await;
        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(body["error"], "not_pending");
    }
    assert_eq!(rig.decided().await, 1);
}

#[tokio::test]
async fn a_rejected_proposal_is_never_evaluated() {
    let rig = rig(Some(TOKEN)).await;
    let id = rig.queue(&rig.envelope("p1", 0)).await;
    let (status, body) = rig
        .admin(
            Method::POST,
            &format!("/admin/proposals/{id}/reject"),
            Some(json!({ "note": "너무 이르다" })),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let item: ReviewItem = serde_json::from_value(body).unwrap();
    assert_eq!(item.status, ReviewStatus::Rejected);
    assert_eq!(item.note.as_deref(), Some("너무 이르다"));
    assert_eq!(rig.decided().await, 0);
    let (status, _) = rig
        .admin(
            Method::POST,
            &format!("/admin/proposals/{id}/approve"),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(rig.decided().await, 0);
}

#[tokio::test]
async fn approval_runs_the_normal_validation_and_marks_failures_invalid() {
    let rig = rig(Some(TOKEN)).await;
    let mut envelope = rig.envelope("p1", 0);
    envelope.proposer = "no_such_faction".into();
    let id = rig.queue(&envelope).await;
    let (status, body) = rig
        .admin(
            Method::POST,
            &format!("/admin/proposals/{id}/approve"),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let approved: ReviewApproved = serde_json::from_value(body).unwrap();
    assert_eq!(approved.item.status, ReviewStatus::Invalid);
    assert!(!approved.decision.accepted);
    assert_eq!(approved.item.note, approved.decision.reject_reason);
    assert!(approved.item.note.is_some());
}

#[tokio::test]
async fn edits_keep_the_before_and_after_in_the_audit_trail() {
    let rig = rig(Some(TOKEN)).await;
    let original = rig.envelope("p1", 0);
    let id = rig.queue(&original).await;
    let mut edited = original.clone();
    edited.body = ProposalBody::Chief {
        action: ChiefAction::Wait,
    };
    edited.based_on_version = 9;
    let path = format!("/admin/proposals/{id}");

    // 제안 ID·계층은 못 바꾼다.
    let mut renamed = edited.clone();
    renamed.proposal_id = "other".into();
    let (status, body) = rig
        .admin(Method::PUT, &path, Some(json!({ "proposal": renamed })))
        .await;
    assert_eq!(
        (status, body["error"].as_str()),
        (StatusCode::BAD_REQUEST, Some("proposal_id_changed"))
    );
    let mut relayered = edited.clone();
    relayered.layer = AiLayer::World;
    let (status, _) = rig
        .admin(Method::PUT, &path, Some(json!({ "proposal": relayered })))
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, _) = rig
        .admin(
            Method::PUT,
            &path,
            Some(json!({ "proposal": edited, "note": "버전 갱신" })),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    rig.admin(Method::POST, &format!("{path}/approve"), None)
        .await;

    let (status, body) = rig.admin(Method::GET, &path, None).await;
    assert_eq!(status, StatusCode::OK);
    let detail: ReviewDetail = serde_json::from_value(body).unwrap();
    assert_eq!(detail.item.proposal, edited);
    let actions: Vec<_> = detail.audit.iter().map(|entry| entry.action).collect();
    assert_eq!(
        actions,
        [
            ReviewAction::Submitted,
            ReviewAction::Edited,
            ReviewAction::Approved,
            ReviewAction::Applied
        ]
    );
    assert_eq!(detail.audit[1].before.as_ref(), Some(&original));
    assert_eq!(detail.audit[1].after.as_ref(), Some(&edited));
    assert_eq!(detail.audit[1].note.as_deref(), Some("버전 갱신"));

    // 끝난 항목은 고칠 수 없다.
    let (status, _) = rig
        .admin(Method::PUT, &path, Some(json!({ "proposal": edited })))
        .await;
    assert_eq!(status, StatusCode::CONFLICT);
}

#[tokio::test]
async fn unknown_items_and_bad_filters_are_reported() {
    let rig = rig(Some(TOKEN)).await;
    for (method, path) in [
        (Method::GET, "/admin/proposals/99"),
        (Method::POST, "/admin/proposals/99/approve"),
        (Method::POST, "/admin/proposals/99/reject"),
    ] {
        let (status, _) = rig.admin(method, path, None).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{path}");
    }
    let (status, body) = rig
        .admin(Method::GET, "/admin/proposals?status=bogus", None)
        .await;
    assert_eq!(
        (status, body["error"].as_str()),
        (StatusCode::BAD_REQUEST, Some("bad_status"))
    );
}

#[tokio::test]
async fn the_token_also_guards_the_older_admin_read_paths() {
    let rig = rig(Some(TOKEN)).await;
    let (status, _) = rig.call(Method::GET, "/api/ai/proposals", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _) = rig
        .call(Method::GET, "/api/ai/proposals", Some(TOKEN), None)
        .await;
    assert_eq!(status, StatusCode::OK);
}

/// 소유 없는 기본 캐릭터가 저장소에도 있는 월드 (영속 모드가 시작 때 맞춰 놓는 상태).
async fn claim_rig() -> (Rig, Arc<MemoryStorage>, u64) {
    let mut rig = rig(Some(TOKEN)).await;
    let storage = Arc::new(MemoryStorage::new());
    let character = rig
        .app
        .world(DEV_WORLD_ID)
        .unwrap()
        .run(|state| state.roster.primary())
        .await
        .unwrap();
    let saved = PersistedWorld {
        last_seq: 0,
        state_version: 1,
        game_time: 0,
        time_scale: 6.0,
        clock_running: true,
        saved_at_ms: 0,
        state: json!({}),
        jobs: vec![],
        roamers: vec![],
        factions: vec![],
        territories: vec![],
        incidents: vec![],
        characters: vec![CharacterRecord {
            character_id: character,
            doc: json!({}),
            owner: None,
        }],
    };
    storage.commit(DEV_WORLD_ID, &[], &saved).await.unwrap();
    rig.app = rig.app.with_characters(storage.clone());
    (rig, storage, character)
}

fn claim_path(account: &str) -> String {
    format!("/admin/accounts/{account}/claim-character")
}

#[tokio::test]
async fn claim_needs_the_admin_token() {
    let (rig, _, character) = claim_rig().await;
    let body = json!({ "character_id": character });
    let (status, _) = rig
        .call(Method::POST, &claim_path("ana"), None, Some(body.clone()))
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _) = rig
        .call(Method::POST, &claim_path("ana"), Some("wrong"), Some(body))
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let owner = rig.owner_of(character).await;
    assert_eq!(owner, None, "거절된 호출은 아무것도 묶지 않는다");
}

#[tokio::test]
async fn claim_binds_an_unowned_character_once_and_is_idempotent() {
    let (rig, storage, character) = claim_rig().await;
    let body = json!({ "character_id": character });
    let (status, answer) = rig
        .admin(Method::POST, &claim_path("ana"), Some(body.clone()))
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(answer["outcome"], "assigned");
    assert_eq!(rig.owner_of(character).await, Some(AccountId::new("ana")));
    let (status, answer) = rig
        .admin(
            Method::POST,
            "/api/admin/accounts/ana/claim-character",
            Some(body.clone()),
        )
        .await;
    assert_eq!(
        (status, &answer["outcome"]),
        (StatusCode::OK, &json!("already_owned"))
    );
    // 이미 소유자가 있는 캐릭터는 다른 계정이 가져가지 못한다.
    let (status, answer) = rig
        .admin(Method::POST, &claim_path("bea"), Some(body))
        .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(answer["error"], "owned_by_other");
    assert_eq!(rig.owner_of(character).await, Some(AccountId::new("ana")));
    let audit = storage.audit_entries(DEV_WORLD_ID, 10).await.unwrap();
    let outcomes: Vec<_> = audit
        .iter()
        .map(|entry| entry.detail["outcome"].clone())
        .collect();
    assert_eq!(
        outcomes,
        [
            json!("owned_by_other"),
            json!("already_owned"),
            json!("assigned")
        ]
    );
    assert!(!format!("{audit:?}").contains(TOKEN));
}

#[tokio::test]
async fn claim_rejects_unknown_characters_and_bad_account_ids() {
    let (rig, _, character) = claim_rig().await;
    let (status, _) = rig
        .admin(
            Method::POST,
            &claim_path("ana"),
            Some(json!({ "character_id": character + 99 })),
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, answer) = rig
        .admin(
            Method::POST,
            &claim_path("a%20b"),
            Some(json!({ "character_id": character })),
        )
        .await;
    assert_eq!(
        (status, &answer["error"]),
        (StatusCode::BAD_REQUEST, &json!("bad_account_id"))
    );
    let (status, _) = rig
        .admin(
            Method::POST,
            &claim_path("ana"),
            Some(json!({ "character_id": "x" })),
        )
        .await;
    assert!(status.is_client_error());
    assert_eq!(rig.owner_of(character).await, None);
}
