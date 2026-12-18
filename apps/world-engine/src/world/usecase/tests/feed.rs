//! 수동 급식 `feed_unit`: 식량 1·유닛당 하루 한 번·유대감 +3, 거절 사유, 멱등 재요청.

use living_world_domain::EntityId;
use living_world_domain::attributes::Attributes;
use living_world_domain::ids::MonsterSpeciesId;
use living_world_domain::time::GameTime;
use living_world_domain::unit::{Unit, UnitGrowth, UnitKind, UnitStatus};
use living_world_protocol::{ActionId, BondReason, ErrorCode, EventBody, EventSeq};

use super::fixture::{Fixture, fixture, request};
use crate::world::errors::WorldError;
use crate::world::usecase::snapshot;
use crate::world::usecase::view::available_ids;

/// 하루(게임 86400 초 = 실제 14400 초, 6 배속)를 넘기는 시간.
const A_DAY_REAL_SECONDS: u64 = 14_400;

fn wolf(id: u64, status: UnitStatus) -> Unit {
    Unit {
        id: EntityId(id),
        name: "늑대".into(),
        kind: UnitKind::CapturedMonster {
            species: MonsterSpeciesId::new("wolf"),
        },
        stats: Attributes::ZERO,
        hp: 10,
        status,
        growth: UnitGrowth::fresh(),
        upkeep: Default::default(),
        sheet: Default::default(),
    }
}

fn mercenary(id: u64) -> Unit {
    Unit {
        kind: UnitKind::Mercenary,
        growth: UnitGrowth::default(),
        upkeep: Default::default(),
        sheet: Default::default(),
        ..wolf(id, UnitStatus::Ready)
    }
}

async fn world(food: u32) -> Fixture {
    let world = fixture();
    world
        .store
        .run(move |state| {
            state.character.food = food;
            state.army.try_add(wolf(1, UnitStatus::Ready)).unwrap();
            state.army.try_add(wolf(2, UnitStatus::Injured)).unwrap();
            state.army.try_add(mercenary(3)).unwrap();
            state.pending.hold(wolf(100, UnitStatus::Ready)).unwrap();
        })
        .await
        .unwrap();
    world
}

fn message(error: WorldError) -> (ErrorCode, String) {
    match error {
        WorldError::Rejected(api) => (api.code, api.message),
        other => panic!("{other:?}"),
    }
}

async fn feed(world: &Fixture, id: &str, version: u64, key: &str) -> Result<(), WorldError> {
    world
        .act(request(ActionId::FeedUnit, Some(id), version, key))
        .await
}

#[tokio::test]
async fn feeding_costs_one_food_and_adds_three_bond() {
    let world = world(5).await;
    feed(&world, "1", 1, "a").await.unwrap();
    let (food, bond, events) = world
        .store
        .run(|s| {
            (
                s.character.food,
                s.army.get(EntityId(1)).unwrap().growth.bond,
                s.events.since(EventSeq(0)),
            )
        })
        .await
        .unwrap();
    assert_eq!((food, bond), (4, Some(23)));
    assert!(matches!(
        events[0].body,
        EventBody::BondChanged {
            delta: 3,
            bond: 23,
            reason: BondReason::FeedAction,
            ..
        }
    ));
    assert_eq!(world.version().await.0, 2);
}

#[tokio::test]
async fn a_unit_is_fed_once_per_game_day_and_again_the_next_day() {
    let world = world(20).await;
    feed(&world, "1", 1, "a").await.unwrap();
    let (code, text) = message(feed(&world, "1", 2, "b").await.unwrap_err());
    assert_eq!(code, ErrorCode::InvalidAction);
    assert!(text.contains("급식 완료"), "{text}");
    world.time.advance_seconds(A_DAY_REAL_SECONDS);
    world.settle().await;
    let version = world.version().await.0;
    feed(&world, "1", version, "c").await.unwrap();
    let food = world.store.run(|s| s.character.food).await.unwrap();
    // 20 − 급식 1 − 자정 정산(포획 2+2, 용병 1) 5 − 급식 1.
    assert_eq!(food, 13);
}

#[tokio::test]
async fn rejections_leave_the_state_alone() {
    let world = world(0).await;
    let (code, text) = message(feed(&world, "1", 1, "a").await.unwrap_err());
    assert_eq!(code, ErrorCode::InvalidAction);
    assert!(text.contains("식량"), "{text}");
    world.store.run(|s| s.character.food = 3).await.unwrap();
    for id in ["2", "3", "100"] {
        let (code, _) = message(feed(&world, id, 1, id).await.unwrap_err());
        assert_eq!(code, ErrorCode::InvalidAction, "{id}");
    }
    let (code, _) = message(feed(&world, "999", 1, "z").await.unwrap_err());
    assert_eq!(code, ErrorCode::TargetNotFound);
    let (food, version) = world
        .store
        .run(|s| (s.character.food, s.state_version.0))
        .await
        .unwrap();
    assert_eq!((food, version), (3, 1));
}

#[tokio::test]
async fn a_replayed_request_does_not_feed_twice() {
    let world = world(5).await;
    feed(&world, "1", 1, "same").await.unwrap();
    feed(&world, "1", 1, "same").await.unwrap();
    let (food, bond) = world
        .store
        .run(|s| {
            (
                s.character.food,
                s.army.get(EntityId(1)).unwrap().growth.bond,
            )
        })
        .await
        .unwrap();
    assert_eq!((food, bond), (4, Some(23)));
}

#[tokio::test]
async fn feed_unit_is_offered_only_while_someone_can_eat() {
    let world = world(5).await;
    let offered = |world: &Fixture| {
        let store = world.store.clone();
        async move {
            store
                .run(|s| available_ids(s, GameTime(0)).contains(&ActionId::FeedUnit))
                .await
                .unwrap()
        }
    };
    assert!(offered(&world).await);
    world.store.run(|s| s.character.food = 0).await.unwrap();
    assert!(!offered(&world).await);
}

#[tokio::test]
async fn the_snapshot_says_per_unit_whether_feeding_is_possible() {
    let world = world(5).await;
    let can_feed = |world: &Fixture| {
        let (store, clock) = (world.store.clone(), world.clock.clone());
        async move {
            let army = snapshot(&store, clock, Default::default())
                .await
                .unwrap()
                .army;
            army.units.iter().map(|u| u.can_feed).collect::<Vec<_>>()
        }
    };
    // 늑대(준비), 늑대(부상), 용병.
    assert_eq!(can_feed(&world).await, [Some(true), Some(false), None]);
    feed(&world, "1", 1, "a").await.unwrap();
    assert_eq!(can_feed(&world).await, [Some(false), Some(false), None]);
    world.store.run(|s| s.character.food = 0).await.unwrap();
    world.time.advance_seconds(A_DAY_REAL_SECONDS);
    assert_eq!(can_feed(&world).await, [Some(false), Some(false), None]);
}

#[tokio::test]
async fn the_daily_settlement_feeds_or_starves_bonds_in_order() {
    // 식량 2: 첫 늑대만 먹고 나머지는 굶는다.
    let world = world(2).await;
    world.time.advance_seconds(A_DAY_REAL_SECONDS);
    world.settle().await;
    let bonds: Vec<_> = world
        .store
        .run(|s| s.events.since(EventSeq(0)))
        .await
        .unwrap()
        .into_iter()
        .filter_map(|event| match event.body {
            EventBody::BondChanged {
                unit_id,
                delta,
                bond,
                reason,
            } => Some((unit_id, delta, bond, reason)),
            _ => None,
        })
        .collect();
    assert_eq!(
        bonds,
        [
            (EntityId(1), 1, 21, BondReason::Fed),
            (EntityId(2), -3, 17, BondReason::Starved),
        ]
    );
}

#[tokio::test]
async fn the_snapshot_marks_which_units_can_go_to_battle() {
    let world = world(5).await;
    // 시험용 유닛은 최대 HP 가 0 이라 회복 계산이 HP 를 0 으로 깎는다. HP 가 있는 유닛으로 바꾼다.
    world
        .store
        .run(|s| {
            for id in 1..=3 {
                s.army.get_mut(EntityId(id)).unwrap().stats.max_hp = 10;
            }
        })
        .await
        .unwrap();
    let ready = |world: &Fixture| {
        let (store, clock) = (world.store.clone(), world.clock.clone());
        async move {
            let army = snapshot(&store, clock, Default::default())
                .await
                .unwrap()
                .army;
            army.units
                .iter()
                .map(|u| u.battle_ready)
                .collect::<Vec<_>>()
        }
    };
    // 늑대(준비), 늑대(부상), 용병.
    assert_eq!(ready(&world).await, [true, false, true]);
    world
        .store
        .run(|s| {
            let mercenary = s.army.units()[2].id;
            s.army.get_mut(mercenary).unwrap().upkeep.morale = Some(10);
        })
        .await
        .unwrap();
    assert_eq!(ready(&world).await, [true, false, false], "사기 20 미만");
}
