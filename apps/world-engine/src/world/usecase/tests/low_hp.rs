//! 아주 낮은 HP 로 이동 중 접촉을 만나면 전투 없이 접촉 전에 멈춘다 (D-024).
//! 확정 조우 경로(30 분)의 첫 판정(10 게임분)에서 접촉이 난다.

use living_world_domain::time::Position;
use living_world_protocol::{ActionId, EventBody, EventSeq, PauseReason};

use super::fixture::{Fixture, fixture, go, request};
use crate::world::usecase::snapshot;

const TEN_MINUTES: u64 = 100;

/// HP `hp` 로 확정 조우 경로를 출발해 첫 판정 시각까지 보낸다. `flag` 는 `continue_after_battle`.
async fn walk_with_hp(hp: u32, flag: Option<bool>) -> Fixture {
    let f = fixture();
    f.set_route(10, 30).await;
    f.store
        .run(move |state| state.character.hp = hp)
        .await
        .unwrap();
    let mut req = go("north_forest", 1, "a");
    req.continue_after_battle = flag;
    f.act(req).await.unwrap();
    f.time.advance_seconds(TEN_MINUTES);
    f.settle().await;
    f
}

async fn kinds(f: &Fixture) -> Vec<&'static str> {
    f.store
        .run(|state| state.events.since(EventSeq(0)))
        .await
        .unwrap()
        .into_iter()
        .filter_map(|event| match event.body {
            EventBody::EncounterStarted { .. } => Some("encounter"),
            EventBody::MovePaused { .. } => Some("paused"),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn low_hp_stops_the_move_before_contact_instead_of_a_battle() {
    let f = walk_with_hp(10, None).await;
    assert!(matches!(
        f.position().await,
        Position::StoppedOnRoute { .. }
    ));
    assert_eq!(kinds(&f).await, ["paused"]);
    let (encounter, cooldown) = f
        .store
        .run(|state| (state.encounter.is_some(), state.encounter_cooldown_until))
        .await
        .unwrap();
    assert!(!encounter, "전투를 만들지 않는다");
    assert!(cooldown.is_some(), "도주와 같은 쿨다운이 걸린다");
    let snap = snapshot(&f.store, f.clock.clone(), Default::default())
        .await
        .unwrap();
    assert_eq!(snap.paused_move.unwrap().reason, PauseReason::LowHp);
}

#[tokio::test]
async fn a_paused_low_hp_move_can_be_resumed_or_rested() {
    let f = walk_with_hp(10, None).await;
    let snap = snapshot(&f.store, f.clock.clone(), Default::default())
        .await
        .unwrap();
    let ids = &snap.available_actions;
    assert!(ids.contains(&ActionId::ResumeMove), "{ids:?}");
    assert!(ids.contains(&ActionId::Rest), "{ids:?}");
    let version = f.version().await.0;
    f.act(request(ActionId::ResumeMove, None, version, "r"))
        .await
        .unwrap();
    assert!(
        snapshot(&f.store, f.clock.clone(), Default::default())
            .await
            .unwrap()
            .movement
            .is_some()
    );
}

#[tokio::test]
async fn healthy_or_opted_out_moves_still_meet_the_contact() {
    // 70 은 1 레벨 최대 HP: 30% 이상이면 지금처럼 접촉한다.
    assert_eq!(kinds(&walk_with_hp(70, None).await).await, ["encounter"]);
    // 이어 가기를 끈 이동은 멈춤 선택지 없이 예전처럼 전투가 열린다.
    assert_eq!(
        kinds(&walk_with_hp(10, Some(false)).await).await,
        ["encounter"]
    );
}
