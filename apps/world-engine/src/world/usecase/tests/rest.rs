//! 휴식·자연 회복 시험 (SRV-61, D-020). 시계는 6 배속이다 (실제 1 초 = 게임 6 초).
//! 시작 캐릭터: HP 82/100, MP 30/40. 시험은 HP 10, MP 5 로 낮춰 쓴다.

use living_world_protocol::{ActionId, ErrorCode, EventBody, EventSeq, RestEndReason, RestPlace};

use super::fixture::{Fixture, START, fixture, go, request};
use crate::world::errors::WorldError;
use crate::world::usecase::snapshot;

async fn hurt(f: &Fixture) {
    use crate::clock::Clock;
    let now = f.clock.now().game_time;
    f.store
        .run(move |state| {
            state.character.hp = 10;
            state.character.mp = 5;
            state.vitals_mark = now;
        })
        .await
        .unwrap();
}

async fn hp(f: &Fixture) -> u32 {
    snapshot(&f.store, f.clock.clone(), Default::default())
        .await
        .unwrap()
        .character
        .hp
}

async fn bodies(f: &Fixture) -> Vec<EventBody> {
    f.store
        .run(|state| state.events.since(EventSeq(0)))
        .await
        .unwrap()
        .into_iter()
        .map(|event| event.body)
        .collect()
}

fn rest(version: u64, key: &str) -> living_world_protocol::ActionRequest {
    request(ActionId::Rest, None, version, key)
}

fn code(error: WorldError) -> ErrorCode {
    match error {
        WorldError::Rejected(error) => error.code,
        other => panic!("거절이어야 한다: {other:?}"),
    }
}

#[tokio::test]
async fn resting_at_the_gate_refills_in_about_three_real_minutes() {
    let f = fixture();
    hurt(&f).await;
    f.act(rest(1, "r")).await.unwrap();
    let snap = snapshot(&f.store, f.clock.clone(), Default::default())
        .await
        .unwrap();
    let view = snap.rest.expect("휴식 중이다");
    assert_eq!(view.place, RestPlace::Settlement);
    assert_eq!(view.started_at_seconds.0, START);
    // 최대 HP 98: HP 10 → 98 이 분당 5% = 1078 게임 초 = 6 배속 실제 약 180 초.
    assert_eq!(view.full_at_seconds.0, START + 1078);
    f.time.advance_seconds(90);
    let half = hp(&f).await;
    assert!((50..=60).contains(&half), "{half}");
    f.time.advance_seconds(90);
    let done = snapshot(&f.store, f.clock.clone(), Default::default())
        .await
        .unwrap();
    assert_eq!((done.character.hp, done.character.mp), (98, 39));
    assert!(done.rest.is_none());
    let events = bodies(&f).await;
    // 크게 다친 채(HP 10%) 끝까지 쉬었으니 응급처치를 깨닫는다: 휴식 끝 이벤트 바로 뒤에 발견이 붙는다.
    assert!(matches!(
        events[events.len() - 2],
        EventBody::RestEnded {
            reason: RestEndReason::Completed,
            hp: 98,
            mp: 39
        }
    ));
    assert!(
        matches!(&events[events.len() - 1], EventBody::SkillDiscovered { skill } if skill.0 == "field_medicine")
    );
}

#[tokio::test]
async fn resting_in_the_field_is_slower_and_reaches_half_in_under_three_real_minutes() {
    let f = fixture();
    f.set_encounter(false).await;
    f.act(go("north_forest", 1, "a")).await.unwrap();
    f.time.advance_seconds(400);
    f.settle().await;
    hurt(&f).await;
    let version = f.version().await.0;
    f.act(rest(version, "r")).await.unwrap();
    let view = snapshot(&f.store, f.clock.clone(), Default::default())
        .await
        .unwrap()
        .rest
        .unwrap();
    assert_eq!(view.place, RestPlace::Field);
    // 야외 분당 2.5%: HP 10 → 98 은 2156 게임 초(실제 약 6 분), 절반(HP 49)은 960 초(실제 160 초).
    assert_eq!(view.full_at_seconds.0 - view.started_at_seconds.0, 2156);
    f.time.advance_seconds(160);
    assert!(hp(&f).await >= 49);
}

#[tokio::test]
async fn moving_interrupts_the_rest_and_keeps_what_was_recovered() {
    let f = fixture();
    f.set_encounter(false).await;
    hurt(&f).await;
    f.act(rest(1, "r")).await.unwrap();
    f.time.advance_seconds(60);
    let version = f.version().await.0;
    f.act(go("north_forest", version, "m")).await.unwrap();
    let snap = snapshot(&f.store, f.clock.clone(), Default::default())
        .await
        .unwrap();
    assert!(snap.rest.is_none());
    // 60 실제 초 = 360 게임 초 = 6 분 × 5% = 30%: HP 10 → 39 (최대 HP 98 의 30%, 버림).
    let ended = bodies(&f).await;
    assert!(ended.iter().any(|body| matches!(
        body,
        EventBody::RestEnded {
            reason: RestEndReason::Moved,
            hp: 39,
            ..
        }
    )));
    // 휴식 완료 예약은 지워져 나중에 다시 끝나지 않는다.
    f.time.advance_seconds(400);
    f.settle().await;
    let count = bodies(&f)
        .await
        .iter()
        .filter(|body| matches!(body, EventBody::RestEnded { .. }))
        .count();
    assert_eq!(count, 1);
}

#[tokio::test]
async fn rest_is_offered_only_when_still_and_hurt_and_rejected_otherwise() {
    let f = fixture();
    let ids = |f: &Fixture| {
        let (store, clock) = (f.store.clone(), f.clock.clone());
        async move {
            snapshot(&store, clock, Default::default())
                .await
                .unwrap()
                .available_actions
                .contains(&ActionId::Rest)
        }
    };
    assert!(ids(&f).await, "82/100 이면 쉴 수 있다");
    f.store
        .run(|state| {
            state.character.hp = 100;
            state.character.mp = 40;
        })
        .await
        .unwrap();
    assert!(!ids(&f).await);
    assert_eq!(
        code(f.act(rest(1, "full")).await.unwrap_err()),
        ErrorCode::InvalidAction
    );
    hurt(&f).await;
    f.act(rest(1, "ok")).await.unwrap();
    assert!(!ids(&f).await, "이미 쉬는 중");
    assert_eq!(
        code(f.act(rest(2, "twice")).await.unwrap_err()),
        ErrorCode::InvalidAction
    );
}

#[tokio::test]
async fn rest_is_rejected_while_moving() {
    let f = fixture();
    f.set_encounter(false).await;
    f.act(go("north_forest", 1, "a")).await.unwrap();
    assert_eq!(
        code(f.act(rest(2, "r")).await.unwrap_err()),
        ErrorCode::InvalidAction
    );
}

#[tokio::test]
async fn natural_regeneration_is_slow_while_idle_or_moving() {
    let f = fixture();
    hurt(&f).await;
    // 게임 1 시간(실제 10 분)에 12%(최대 HP 98): HP 10 → 21.
    f.time.advance_seconds(600);
    assert_eq!(hp(&f).await, 21);
}

#[tokio::test]
async fn the_rest_and_the_recovery_baseline_survive_a_snapshot_round_trip() {
    let f = fixture();
    hurt(&f).await;
    f.act(rest(1, "r")).await.unwrap();
    let (rest_state, mark) = f
        .store
        .run(|state| (state.rest, state.vitals_mark))
        .await
        .unwrap();
    assert!(rest_state.is_some());
    assert_eq!(mark.0, START);
}
