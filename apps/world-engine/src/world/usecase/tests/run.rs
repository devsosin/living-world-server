//! 달리기 시험 (SRV-44, D-005): 이동 중 토글, 스태미나 바닥 자동 걷기, 회복, 거절, 재시작 복구.
//! 지도는 성문-숲 30 분 걷기(2 km)로 줄여 쓴다 (실제 6 배속 → 실제 5 분).

use living_world_domain::character::Stamina;
use living_world_domain::time::GameTime;
use living_world_protocol::{
    ActionId, ActionRequest, ErrorCode, EventBody, EventSeq, MoveMode, MoveModeReason,
    PathPreviewQuery, StateVersion,
};

use super::fixture::{START, fixture, go, request};
use crate::world::errors::WorldError;
use crate::world::usecase::{path_preview, snapshot};

fn set_mode(mode: MoveMode, version: u64, key: &str) -> ActionRequest {
    let mut req = request(ActionId::SetMoveMode, None, version, key);
    req.mode = Some(mode);
    req
}

async fn arrival(f: &super::fixture::Fixture) -> u64 {
    snapshot(&f.store, f.clock.clone(), Default::default())
        .await
        .unwrap()
        .movement
        .unwrap()
        .arrives_at_seconds
        .0
}

fn code(error: WorldError) -> ErrorCode {
    match error {
        WorldError::Rejected(error) => error.code,
        other => panic!("거절이어야 한다: {other:?}"),
    }
}

#[tokio::test]
async fn toggling_to_run_mid_move_shortens_only_the_remaining_leg() {
    let f = fixture();
    f.set_encounter(false).await;
    f.act(go("north_forest", 1, "a")).await.unwrap();
    assert_eq!(arrival(&f).await, START + 1800);
    // 실제 150 초 = 게임 15 분: 절반을 걸었다.
    f.time.advance_seconds(150);
    f.act(set_mode(MoveMode::Run, 2, "b")).await.unwrap();
    // 남은 900 걷기 초가 ÷1.5 = 600 초.
    assert_eq!(arrival(&f).await, START + 900 + 600);
    assert_eq!(f.version().await, StateVersion(3));
    let snap = snapshot(&f.store, f.clock.clone(), Default::default())
        .await
        .unwrap();
    let movement = snap.movement.unwrap();
    assert_eq!(movement.mode, MoveMode::Run);
    assert_eq!(movement.progress, 0.5);
    assert!(movement.mode_switch.is_none());
    assert!(snap.available_actions.contains(&ActionId::SetMoveMode));
    // 도착 직전엔 이동 중, 도착 시각에 확정된다 (경로는 다시 찾지 않았다).
    f.time.advance_seconds(99);
    f.settle().await;
    assert_eq!(f.kinds().await, ["started", "other"]);
    f.time.advance_seconds(1);
    f.settle().await;
    assert_eq!(f.kinds().await, ["started", "other", "completed"]);
}

#[tokio::test]
async fn toggling_back_to_walk_restores_the_walking_pace() {
    let f = fixture();
    f.set_encounter(false).await;
    let mut run = go("north_forest", 1, "a");
    run.mode = Some(MoveMode::Run);
    f.act(run).await.unwrap();
    assert_eq!(arrival(&f).await, START + 1200);
    f.time.advance_seconds(100);
    f.act(set_mode(MoveMode::Walk, 2, "b")).await.unwrap();
    // 600 게임 초를 달려 900 걷기 초를 갔다: 남은 900 은 걷는다.
    assert_eq!(arrival(&f).await, START + 600 + 900);
}

#[tokio::test]
async fn toggle_is_rejected_when_not_moving_or_already_in_that_mode() {
    let f = fixture();
    f.set_encounter(false).await;
    let error = f.act(set_mode(MoveMode::Run, 1, "a")).await.unwrap_err();
    assert_eq!(code(error), ErrorCode::InvalidAction);
    f.act(go("north_forest", 1, "b")).await.unwrap();
    let error = f.act(set_mode(MoveMode::Walk, 2, "c")).await.unwrap_err();
    assert_eq!(code(error), ErrorCode::InvalidAction);
    let mut missing = request(ActionId::SetMoveMode, None, 2, "d");
    missing.mode = None;
    assert_eq!(
        code(f.act(missing).await.unwrap_err()),
        ErrorCode::InvalidAction
    );
    assert_eq!(f.version().await, StateVersion(2));
}

#[tokio::test]
async fn running_out_of_stamina_falls_back_to_walking_without_rejection() {
    let f = fixture();
    f.set_encounter(false).await;
    f.store
        .run(|state| {
            state.character.stamina = Some(Stamina {
                current: 10,
                max: 100,
            });
            state.stamina_mark = GameTime(START);
        })
        .await
        .unwrap();
    let mut run = go("north_forest", 1, "a");
    run.mode = Some(MoveMode::Run);
    f.act(run).await.unwrap();
    // 스태미나 10 은 달리기 5 분(300 초)이면 바닥난다: 그동안 450 걷기 초를 간다.
    let snap = snapshot(&f.store, f.clock.clone(), Default::default())
        .await
        .unwrap();
    let movement = snap.movement.unwrap();
    assert_eq!(movement.mode, MoveMode::Run);
    assert_eq!(
        movement.mode_switch.map(|s| s.at_seconds),
        Some(GameTime(START + 300))
    );
    assert_eq!(movement.arrives_at_seconds.0, START + 300 + 1350);
    // 전환 시각을 지나면 서버가 걷기로 돌리고 이벤트를 남긴다.
    f.time.advance_seconds(60);
    f.settle().await;
    let events = f
        .store
        .run(|state| state.events.since(EventSeq(0)))
        .await
        .unwrap();
    let changed: Vec<_> = events
        .iter()
        .filter_map(|e| match &e.body {
            EventBody::MoveModeChanged {
                mode,
                reason,
                stamina,
                ..
            } => Some((*mode, *reason, stamina.current)),
            _ => None,
        })
        .collect();
    assert_eq!(
        changed,
        [(MoveMode::Walk, MoveModeReason::StaminaDepleted, 0)]
    );
    assert_eq!(f.version().await, StateVersion(3));
    let after = snapshot(&f.store, f.clock.clone(), Default::default())
        .await
        .unwrap();
    assert_eq!(after.movement.unwrap().mode, MoveMode::Walk);
}

#[tokio::test]
async fn turning_run_on_with_an_empty_bar_is_answered_with_walk_not_rejected() {
    let f = fixture();
    f.set_encounter(false).await;
    f.store
        .run(|state| {
            state.character.stamina = Some(Stamina {
                current: 0,
                max: 100,
            });
            state.stamina_mark = GameTime(START);
        })
        .await
        .unwrap();
    f.act(go("north_forest", 1, "a")).await.unwrap();
    f.act(set_mode(MoveMode::Run, 2, "b")).await.unwrap();
    let events = f
        .store
        .run(|state| state.events.since(EventSeq(0)))
        .await
        .unwrap();
    assert!(matches!(
        events.last().unwrap().body,
        EventBody::MoveModeChanged {
            mode: MoveMode::Walk,
            reason: MoveModeReason::StaminaDepleted,
            ..
        }
    ));
    // 이동 수단 변경은 로그 줄을 남기지 않는다.
    assert!(events.last().unwrap().text.is_empty());
    assert_eq!(arrival(&f).await, START + 1800);
}

#[tokio::test]
async fn stamina_is_spent_while_running_and_recovers_while_resting() {
    let f = fixture();
    f.set_encounter(false).await;
    let mut run = go("north_forest", 1, "a");
    run.mode = Some(MoveMode::Run);
    f.act(run).await.unwrap();
    f.time.advance_seconds(200);
    f.settle().await;
    let spent = snapshot(&f.store, f.clock.clone(), Default::default())
        .await
        .unwrap();
    // 달린 1200 초 = 20 분 × 분당 2 = 40 소모. 시험 캐릭터의 최대치는 60 + 5 × 체력 13 = 125 다.
    assert_eq!(
        spent.character.stamina,
        Some(Stamina {
            current: 85,
            max: 125
        })
    );
    // 멈춰 있으면 분당 3 씩 찬다 (15 분 = 45).
    f.time.advance_seconds(150);
    let rested = snapshot(&f.store, f.clock.clone(), Default::default())
        .await
        .unwrap();
    assert_eq!(
        rested.character.stamina,
        Some(Stamina {
            current: 125,
            max: 125
        })
    );
}

#[tokio::test]
async fn cancel_keeps_the_spent_stamina() {
    let f = fixture();
    f.set_encounter(false).await;
    let mut run = go("north_forest", 1, "a");
    run.mode = Some(MoveMode::Run);
    f.act(run).await.unwrap();
    f.time.advance_seconds(100);
    f.act(request(ActionId::CancelMove, None, 2, "b"))
        .await
        .unwrap();
    let snap = snapshot(&f.store, f.clock.clone(), Default::default())
        .await
        .unwrap();
    // 600 초 = 10 분 × 2 = 20 소모, 멈춘 순간이라 회복 전.
    assert_eq!(
        snap.character.stamina,
        Some(Stamina {
            current: 105,
            max: 125
        })
    );
    assert!(snap.movement.is_none());
}

#[tokio::test]
async fn path_preview_with_run_is_faster_and_changes_nothing() {
    let f = fixture();
    let version = f.version().await;
    let preview = |mode| {
        let f = &f;
        async move {
            path_preview(
                &f.store,
                f.clock.clone(),
                PathPreviewQuery {
                    x: 50.0,
                    y: 60.0,
                    mode,
                },
            )
            .await
            .unwrap()
        }
    };
    let walk = preview(MoveMode::Walk).await;
    let run = preview(MoveMode::Run).await;
    assert_eq!(run.path.mode, MoveMode::Run);
    assert!(run.path.total_seconds < walk.path.total_seconds);
    assert_eq!(f.version().await, version);
}
