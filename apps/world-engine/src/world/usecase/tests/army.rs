//! 부대 관리 행동: 편입·방생·교체·전술, 가득 찼을 때의 거절, 멱등 재요청.

use living_world_domain::EntityId;
use living_world_domain::attributes::Attributes;
use living_world_domain::unit::{Tactic, Unit, UnitKind, UnitStatus};
use living_world_protocol::{ActionId, BattleId, ErrorCode, EventBody, EventSeq, StateChangeCause};

use super::fixture::{Fixture, fixture, request};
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

fn unit(id: u64, name: &str) -> Unit {
    Unit {
        id: EntityId(id),
        name: name.to_owned(),
        kind: UnitKind::Mercenary,
        stats: STATS,
        hp: 30,
        status: UnitStatus::Ready,
        growth: Default::default(),
        upkeep: Default::default(),
        sheet: Default::default(),
    }
}

/// 보류 개체 `pending` 마리와 부대 `army` 명으로 시작한 월드.
async fn world(army: u64, pending: u64) -> Fixture {
    let world = fixture();
    world
        .store
        .run(move |state| {
            state.character.level = 1;
            for id in 1..=army {
                state.army.try_add(unit(id, "병사")).unwrap();
            }
            for id in 100..100 + pending {
                state.pending.hold(unit(id, "늑대")).unwrap();
            }
        })
        .await
        .unwrap();
    world
}

fn rejection(error: WorldError) -> (ErrorCode, String) {
    match error {
        WorldError::Rejected(api) => (api.code, api.message),
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn enlisting_a_pending_unit_moves_it_into_the_army() {
    let world = world(0, 1).await;
    world
        .act(request(ActionId::EnlistUnit, Some("100"), 1, "a"))
        .await
        .unwrap();
    let (army, pending, kinds) = world
        .store
        .run(|s| {
            (
                s.army.used_slots(),
                s.pending.units().len(),
                s.events.since(EventSeq(0)),
            )
        })
        .await
        .unwrap();
    assert_eq!((army, pending), (1, 0));
    assert!(matches!(kinds[0].body, EventBody::UnitEnlisted { .. }));
    assert_eq!(world.version().await.0, 2);
}

#[tokio::test]
async fn a_full_army_refuses_enlisting_and_lists_replacement_candidates() {
    let world = world(8, 1).await;
    let error = world
        .act(request(ActionId::EnlistUnit, Some("100"), 1, "a"))
        .await
        .unwrap_err();
    let (code, message) = rejection(error);
    assert_eq!(code, ErrorCode::SquadFull);
    assert!(
        message.contains("교체 후보") && message.contains("id 1,"),
        "{message}"
    );
    assert_eq!(world.version().await.0, 1, "거절은 상태를 바꾸지 않는다");
}

#[tokio::test]
async fn replacing_releases_one_and_enlists_the_pending_unit() {
    let world = world(8, 1).await;
    let mut replace = request(ActionId::ReplaceUnit, Some("100"), 1, "a");
    replace.replace_target_id = Some("3".into());
    world.act(replace).await.unwrap();
    let (has_new, has_old, pending, events) = world
        .store
        .run(|s| {
            (
                s.army.contains(EntityId(100)),
                s.army.contains(EntityId(3)),
                s.pending.units().len(),
                s.events.since(EventSeq(0)),
            )
        })
        .await
        .unwrap();
    assert!(has_new && !has_old && pending == 0);
    assert!(matches!(
        events[0].body,
        EventBody::StateChanged {
            cause: StateChangeCause::UnitReleased { .. }
        }
    ));
    assert!(matches!(events[1].body, EventBody::UnitEnlisted { .. }));
    assert_eq!(events[0].state_version, events[1].state_version);
}

#[tokio::test]
async fn releasing_works_for_army_units_and_pending_ones_but_not_strangers() {
    let world = world(2, 1).await;
    world
        .act(request(ActionId::ReleaseUnit, Some("1"), 1, "a"))
        .await
        .unwrap();
    world
        .act(request(ActionId::ReleaseUnit, Some("100"), 2, "b"))
        .await
        .unwrap();
    let error = world
        .act(request(ActionId::ReleaseUnit, Some("999"), 3, "c"))
        .await
        .unwrap_err();
    assert_eq!(rejection(error).0, ErrorCode::TargetNotFound);
    let (army, pending) = world
        .store
        .run(|s| (s.army.used_slots(), s.pending.units().len()))
        .await
        .unwrap();
    assert_eq!((army, pending), (1, 0));
}

#[tokio::test]
async fn the_same_idempotency_key_does_not_enlist_twice() {
    let world = world(0, 2).await;
    let enlist = request(ActionId::EnlistUnit, Some("100"), 1, "same");
    world.act(enlist.clone()).await.unwrap();
    world.act(enlist).await.unwrap();
    let (army, pending) = world
        .store
        .run(|s| (s.army.used_slots(), s.pending.units().len()))
        .await
        .unwrap();
    assert_eq!((army, pending), (1, 1));
    assert_eq!(world.version().await.0, 2);
}

#[tokio::test]
async fn tactic_is_set_from_the_preset_name_only() {
    let world = world(0, 0).await;
    world
        .act(request(ActionId::SetTactic, Some("attack"), 1, "a"))
        .await
        .unwrap();
    assert_eq!(world.store.run(|s| s.tactic).await.unwrap(), Tactic::Attack);
    let error = world
        .act(request(ActionId::SetTactic, Some("berserk"), 2, "b"))
        .await
        .unwrap_err();
    assert_eq!(rejection(error).0, ErrorCode::InvalidAction);
}

#[tokio::test]
async fn world_actions_are_refused_while_a_battle_is_being_set_up() {
    let world = world(0, 1).await;
    world.store.run(|s| s.engaging = true).await.unwrap();
    let error = world
        .act(request(ActionId::EnlistUnit, Some("100"), 1, "a"))
        .await
        .unwrap_err();
    assert_eq!(rejection(error).0, ErrorCode::InvalidAction);
}

#[tokio::test]
async fn no_actions_are_offered_while_a_battle_is_pending_or_running() {
    let world = world(0, 1).await;
    let offered = |world: &Fixture| {
        let (store, clock) = (world.store.clone(), world.clock.clone());
        async move {
            snapshot(&store, clock, Default::default())
                .await
                .unwrap()
                .available_actions
        }
    };
    assert!(!offered(&world).await.is_empty());

    world.store.run(|s| s.engaging = true).await.unwrap();
    assert!(offered(&world).await.is_empty());

    world
        .store
        .run(|s| {
            s.engaging = false;
            s.battle = Some(BattleId(1));
        })
        .await
        .unwrap();
    assert!(offered(&world).await.is_empty());
}

#[tokio::test]
async fn the_command_cap_follows_the_player_level() {
    let world = world(8, 1).await;
    let cap = |world: &Fixture| {
        let (store, clock) = (world.store.clone(), world.clock.clone());
        async move {
            snapshot(&store, clock, Default::default())
                .await
                .unwrap()
                .army
                .slots_cap
        }
    };
    world.store.run(|s| s.character.level = 1).await.unwrap();
    assert_eq!(cap(&world).await, Some(8));
    world.store.run(|s| s.character.level = 6).await.unwrap();
    assert_eq!(cap(&world).await, Some(10));
    // 레벨이 오른 뒤에는 아홉 번째 유닛을 받을 수 있다.
    world
        .act(request(ActionId::EnlistUnit, Some("100"), 1, "a"))
        .await
        .unwrap();
    let used = world.store.run(|s| s.army.used_slots()).await.unwrap();
    assert_eq!(used, 9);
}
