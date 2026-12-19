//! 전투 입력: 다음 틱에 적용되고 적용 틱이 응답에 남는다. 재접속 스냅샷도 여기서 본다.

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use living_world_protocol::battle::FrameEvent;
use living_world_protocol::{
    BattleActionAccepted, BattleActionRequest, BattleId, BattleInput, BattleMessage, ErrorCode,
    IdempotencyKey,
};
use serde_json::{Value, json};
use tower::ServiceExt;

use super::fixture::{ENEMY, Rig, rig};
use crate::battle::snapshot;
use crate::battle::usecase::submit;
use crate::world::{DEV_WORLD_ID, WorldError};

fn request(key: &str, input: BattleInput) -> BattleActionRequest {
    BattleActionRequest {
        battle_id: BattleId(7),
        idempotency_key: IdempotencyKey(key.into()),
        input,
    }
}

fn guard() -> BattleInput {
    BattleInput::UseSkill {
        skill_id: "guard".into(),
        target_id: None,
    }
}

async fn send(rig: &Rig, request: BattleActionRequest) -> Result<BattleActionAccepted, ErrorCode> {
    let store = rig.app.world(DEV_WORLD_ID).unwrap();
    submit(DEV_WORLD_ID, store, rig.app.battles(), request)
        .await
        .map_err(|error| match error {
            WorldError::Rejected(api) => api.code,
            other => panic!("거절이 아니다: {other:?}"),
        })
}

async fn post(rig: &Rig, body: Value) -> (StatusCode, Value) {
    let request = Request::post("/worlds/dev/actions")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    let response = crate::router(rig.app.clone())
        .oneshot(request)
        .await
        .unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap())
}

#[tokio::test(start_paused = true)]
async fn an_input_is_applied_on_the_next_tick_and_the_tick_is_recorded() {
    let mut rig = rig();
    rig.start(1).await;
    rig.ticks(2).await;
    let accepted = send(&rig, request("k1", guard())).await.unwrap();
    assert_eq!(accepted.applied_tick, 3);
    rig.ticks(2).await;
    let cast: Vec<u32> = rig
        .drain()
        .iter()
        .filter(|f| {
            f.events
                .iter()
                .any(|e| matches!(e, FrameEvent::SkillUsed { skill, .. } if skill == "guard"))
        })
        .map(|f| f.tick)
        .collect();
    assert_eq!(cast, vec![3]);
}

#[tokio::test(start_paused = true)]
async fn a_repeated_key_returns_the_first_answer_and_a_changed_input_conflicts() {
    let rig = rig();
    rig.start(1).await;
    let first = send(&rig, request("k", guard())).await.unwrap();
    rig.ticks(1).await;
    assert_eq!(send(&rig, request("k", guard())).await.unwrap(), first);
    let other = BattleInput::SetAuto;
    assert_eq!(
        send(&rig, request("k", other)).await,
        Err(ErrorCode::IdempotencyKeyConflict)
    );
}

#[tokio::test(start_paused = true)]
async fn rules_reject_an_input_at_intake_without_logging_it() {
    let rig = rig();
    rig.start(1).await;
    let fireball = BattleInput::UseSkill {
        skill_id: "fireball".into(),
        target_id: Some(ENEMY),
    };
    assert_eq!(
        send(&rig, request("a", fireball)).await,
        Err(ErrorCode::OutOfRange)
    );
    let unknown = BattleInput::UseSkill {
        skill_id: "nope".into(),
        target_id: None,
    };
    assert_eq!(
        send(&rig, request("b", unknown)).await,
        Err(ErrorCode::InvalidAction)
    );
}

#[tokio::test(start_paused = true)]
async fn http_battle_input_is_accepted_and_a_wrong_battle_id_is_not_found() {
    let rig = rig();
    rig.start(1).await;
    let body = json!({"battle_id": 7, "idempotency_key": "h1", "action_id": "set_auto"});
    let (status, answer) = post(&rig, body).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(answer["status"], "accepted");
    assert_eq!(answer["applied_tick"], 1);
    let other = json!({"battle_id": 99, "idempotency_key": "h2", "action_id": "set_auto"});
    let (status, answer) = post(&rig, other).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(answer["code"], "BATTLE_NOT_FOUND");
}

#[tokio::test(start_paused = true)]
async fn world_actions_are_rejected_while_a_battle_runs() {
    let rig = rig();
    rig.start(1).await;
    let version = rig.world(|s| s.state_version.0).await;
    let body = json!({
        "action_id": "move_to_location", "target_id": "north_forest",
        "expected_state_version": version, "idempotency_key": "w1"
    });
    let (status, answer) = post(&rig, body).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(answer["code"], "INVALID_ACTION");
}

#[tokio::test(start_paused = true)]
async fn input_after_the_end_is_battle_not_found() {
    let rig = rig();
    rig.start(1).await;
    rig.ticks(160).await;
    assert_eq!(
        send(&rig, request("late", guard())).await,
        Err(ErrorCode::BattleNotFound)
    );
}

#[tokio::test(start_paused = true)]
async fn a_reconnect_mid_battle_gets_the_current_snapshot() {
    let rig = rig();
    rig.start(1).await;
    rig.ticks(3).await;
    let me = rig.world(|state| state.roster.active()).await;
    let Some(BattleMessage::BattleSnapshot(snap)) =
        snapshot(rig.app.battles(), DEV_WORLD_ID, me).await
    else {
        panic!("전투 중인데 스냅샷이 없다");
    };
    assert_eq!(snap.frame.tick, 3);
    assert_eq!(snap.start.battle_id, BattleId(7));
    assert!(!snap.frame.available_actions.is_empty());
    rig.ticks(160).await;
    assert!(
        snapshot(rig.app.battles(), DEV_WORLD_ID, me)
            .await
            .is_none()
    );
}
