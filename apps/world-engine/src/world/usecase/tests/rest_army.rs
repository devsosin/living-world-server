//! 부대 유닛의 휴식·자연 회복 시험 (SRV-64, D-020·D-025). 시계는 6 배속이다.
//! 유닛은 최대 HP 30: 거점 휴식 분당 1.5(50‰), 야외 0.75(25‰). 캐릭터는 시험이 정한 값으로 둔다.

use living_world_domain::EntityId;
use living_world_domain::attributes::Attributes;
use living_world_domain::unit::{Unit, UnitKind, UnitStatus};
use living_world_protocol::{ActionId, ErrorCode, EventBody, EventSeq, RestEndReason, Snapshot};

use super::fixture::{Fixture, START, fixture, request};
use crate::world::errors::WorldError;
use crate::world::usecase::snapshot;

const STATS: Attributes = Attributes {
    max_hp: 30,
    max_mp: 0,
    attack: 5,
    defense: 2,
    accuracy: 5,
    evasion: 2,
};

/// 캐릭터는 `character_hp`(최대 100)·MP 가득, 유닛 하나(부상, HP `unit_hp`/30)로 맞춘다.
async fn setup(f: &Fixture, character_hp: u32, unit_hp: u32) {
    use crate::clock::Clock;
    let now = f.clock.now().game_time;
    f.store
        .run(move |state| {
            state.character.hp = character_hp;
            state.character.mp = state.character.stats.max_mp;
            state.vitals_mark = now;
            state
                .army
                .try_add(Unit {
                    id: EntityId(1),
                    name: "늑대".to_owned(),
                    kind: UnitKind::Mercenary,
                    stats: STATS,
                    hp: unit_hp,
                    status: UnitStatus::Injured,
                    growth: Default::default(),
                    upkeep: Default::default(),
                    sheet: Default::default(),
                })
                .unwrap();
        })
        .await
        .unwrap();
}

async fn snap(f: &Fixture) -> Snapshot {
    snapshot(&f.store, f.clock.clone(), Default::default())
        .await
        .unwrap()
}

fn rest(version: u64) -> living_world_protocol::ActionRequest {
    request(ActionId::Rest, None, version, "r")
}

#[tokio::test]
async fn rest_is_offered_for_a_hurt_unit_even_if_the_character_is_full() {
    let f = fixture();
    setup(&f, 100, 10).await;
    assert!(snap(&f).await.available_actions.contains(&ActionId::Rest));
    f.act(rest(1)).await.unwrap();
    let view = snap(&f).await.rest.expect("쉬는 중");
    // 유닛 HP 10 → 30: 20 ÷ 1.5 = 13.3 분 = 800 게임 초.
    assert_eq!(view.full_at_seconds.0, START + 800);
}

#[tokio::test]
async fn full_at_covers_the_slowest_and_unit_hp_rises_like_the_character() {
    let f = fixture();
    setup(&f, 10, 0).await;
    f.act(rest(1)).await.unwrap();
    // 캐릭터 10 → 100 은 1080 초, 유닛 0 → 30 은 1200 초: 느린 유닛에 맞춘다.
    assert_eq!(snap(&f).await.rest.unwrap().full_at_seconds.0, START + 1200);
    f.time.advance_seconds(100); // 게임 600 초 = 10 분
    let mid = snap(&f).await;
    assert!(
        (50..=60).contains(&mid.character.hp),
        "{}",
        mid.character.hp
    );
    assert_eq!(mid.army.units[0].unit.hp, 15);
    assert_eq!(mid.army.units[0].unit.status, UnitStatus::Injured);
    f.time.advance_seconds(100);
    f.settle().await;
    let done = snap(&f).await;
    assert!(done.rest.is_none());
    assert_eq!((done.character.hp, done.army.units[0].unit.hp), (98, 30));
    assert_eq!(
        done.army.units[0].unit.status,
        UnitStatus::Ready,
        "부상이 풀린다"
    );
    let events = f.store.run(|s| s.events.since(EventSeq(0))).await.unwrap();
    assert!(events.iter().any(|e| matches!(
        e.body,
        EventBody::RestEnded {
            reason: RestEndReason::Completed,
            hp: 98,
            ..
        }
    )));
}

#[tokio::test]
async fn rest_is_rejected_when_the_character_and_every_unit_are_full() {
    let f = fixture();
    setup(&f, 100, 30).await;
    let error = f.act(rest(1)).await.unwrap_err();
    match error {
        WorldError::Rejected(api) => assert_eq!(api.code, ErrorCode::InvalidAction),
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn units_regain_hp_slowly_while_standing_and_the_value_is_committed() {
    let f = fixture();
    setup(&f, 100, 0).await;
    f.time.advance_seconds(600); // 게임 1 시간: 자연 회복 12% of 30 = 3.6 → 3
    assert_eq!(snap(&f).await.army.units[0].unit.hp, 3);
    let stored = f.store.run(|s| s.army.units()[0].hp).await.unwrap();
    assert_eq!(stored, 0, "스냅샷은 확정하지 않는다");
}
