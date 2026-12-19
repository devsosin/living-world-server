//! 조우 잠금과 경합 (SRV-75, D-190): 전투가 만들어질 때 개체가 잠기고, 겹친 요청은 월드 액터의 단일 writer 가
//! 먼저 도착한 것만 받고, 잠긴 개체는 다른 플레이어에게 "조우 중" 이며 접근이 거절되고, 전투가 끝나면 풀린다.

use living_world_domain::EntityId;
use living_world_domain::ids::{LocationId, MonsterSpeciesId};
use living_world_domain::roamer::{
    Attitude, Roamer, RoamerAnchor, RoamerId, RoamerKind, RoamerSize,
};
use living_world_protocol::{
    ActionId, BattleEndInfo, BattleId, BattleResult, ErrorCode, NearbyEntry,
};
use living_world_rules::encounter::{LockError, acquire, release_battle};

use super::contact::{fixture_with, world};
use super::fixture::{Fixture, request};
use super::outcome::world as fight_world;
use crate::world::errors::WorldError;
use crate::world::repository::WorldStore;
use crate::world::usecase::battle::abort_engaging;
use crate::world::usecase::engage::setup::prepare;
use crate::world::usecase::{finish_battle, snapshot};

const WOLVES: RoamerId = RoamerId(1);
const OTHER: EntityId = EntityId(900);

fn wolves() -> Roamer {
    Roamer {
        id: WOLVES,
        kind: RoamerKind::MonsterGroup,
        anchor: RoamerAnchor::Location {
            location: LocationId::new("north_forest"),
            radius_km: 0.0,
        },
        name: "늑대 무리".to_owned(),
        species: Some(MonsterSpeciesId::new("wolf")),
        size: RoamerSize::Few,
        attitude: Attitude::Hostile,
        faction: None,
        respawn_at: None,
    }
}

fn end(battle: u64) -> BattleEndInfo {
    BattleEndInfo {
        battle_id: BattleId(battle),
        tick: 10,
        result: BattleResult::Fled,
        tamed: Vec::new(),
        unit_records: Vec::new(),
        place: None,
        replay_available: false,
        party: None,
    }
}

async fn wolf_entry(f: &Fixture) -> NearbyEntry {
    let view = snapshot(&f.store, f.clock.clone(), Default::default())
        .await
        .unwrap();
    view.nearby
        .expect("nearby")
        .entries
        .into_iter()
        .find(|entry| entry.id.0 == "rm_1")
        .expect("rm_1 이 보여야 한다")
}

#[tokio::test]
async fn many_requests_for_one_roamer_give_exactly_one_winner() {
    let f = fixture_with(world(1, vec![wolves()]));
    let attempts: Vec<_> = (0..32u64)
        .map(|n| {
            let store = f.store.clone();
            tokio::spawn(async move {
                store
                    .run(move |state| {
                        acquire(&mut state.locks, WOLVES, 100 + n, &[EntityId(1_000 + n)])
                    })
                    .await
                    .unwrap()
            })
        })
        .collect();
    let mut won = Vec::new();
    for (n, attempt) in attempts.into_iter().enumerate() {
        match attempt.await.unwrap() {
            Ok(()) => won.push(n as u64),
            Err(error) => assert_eq!(error, LockError::Locked),
        }
    }
    assert_eq!(won.len(), 1, "승자는 하나여야 한다: {won:?}");
    let held = f
        .store
        .run(|state| state.locks.get(WOLVES).cloned())
        .await
        .unwrap()
        .expect("잠금");
    assert_eq!(held.battle, 100 + won[0]);
    assert_eq!(held.participants, [EntityId(1_000 + won[0])]);

    // 전투가 끝나면 풀리고 그다음 요청이 잡는다.
    let next = f
        .store
        .run(move |state| {
            release_battle(&mut state.locks, held.battle);
            acquire(&mut state.locks, WOLVES, 999, &[OTHER])
        })
        .await
        .unwrap();
    assert_eq!(next, Ok(()));
}

#[tokio::test]
async fn requests_for_different_roamers_do_not_block_each_other() {
    let f = fixture_with(world(1, vec![wolves()]));
    let result = f
        .store
        .run(|state| {
            let first = acquire(&mut state.locks, RoamerId(1), 1, &[EntityId(1)]);
            let second = acquire(&mut state.locks, RoamerId(2), 2, &[OTHER]);
            (first, second, state.locks.len())
        })
        .await
        .unwrap();
    assert_eq!(result, (Ok(()), Ok(()), 2));
}

#[test]
fn creating_the_battle_locks_the_roamer_for_the_player_only() {
    let mut state = fight_world("orc_scout");
    state.contact = Some(WOLVES);
    let player = state.character.id;
    assert!(prepare(&mut state).is_some());
    let held = state.locks.get(WOLVES).expect("전투가 개체를 잠근다");
    assert_eq!(held.participants, [player]);
    assert_eq!(held.battle, state.last_battle);
    assert!(
        !state.locks.is_engaged_for(WOLVES, player),
        "참가자에게는 조우 중이 아니다"
    );
    assert!(
        state.locks.is_engaged_for(WOLVES, OTHER),
        "비참가자에게는 조우 중이다"
    );
}

#[test]
fn a_second_battle_cannot_be_made_on_a_locked_roamer() {
    let mut state = fight_world("orc_scout");
    state.contact = Some(WOLVES);
    acquire(&mut state.locks, WOLVES, 77, &[OTHER]).unwrap();
    let battles = state.last_battle;
    assert!(
        prepare(&mut state).is_none(),
        "이미 조우 중이면 전투를 만들지 않는다"
    );
    assert_eq!(state.last_battle, battles, "번호도 쓰지 않는다");
    assert_eq!(
        state.locks.get(WOLVES).unwrap().battle,
        77,
        "남의 잠금은 그대로다"
    );
}

#[tokio::test]
async fn an_engaged_roamer_shows_as_engaged_and_refuses_approach() {
    let f = fixture_with(world(1, vec![wolves()]));
    assert!(!wolf_entry(&f).await.engaged);
    f.store
        .run(|state| acquire(&mut state.locks, WOLVES, 77, &[OTHER]))
        .await
        .unwrap()
        .unwrap();

    let during = wolf_entry(&f).await;
    assert!(during.engaged && !during.engageable, "{during:?}");

    let version = f.version().await;
    let error = f
        .act(request(
            ActionId::ApproachNearby,
            Some("rm_1"),
            version.0,
            "approach",
        ))
        .await
        .unwrap_err();
    let WorldError::Rejected(rejected) = error else {
        panic!("거절이어야 한다");
    };
    assert_eq!(rejected.code, ErrorCode::EncounterLocked);
    assert_eq!(rejected.code.http_status(), 422);
    assert_eq!(f.version().await, version, "거절은 상태를 바꾸지 않는다");
}

#[tokio::test]
async fn finishing_the_battle_releases_only_its_own_lock() {
    let f = fixture_with(world(1, vec![wolves()]));
    f.store
        .run(|state| {
            state.battle = Some(BattleId(5));
            state.contact = Some(WOLVES);
            acquire(&mut state.locks, WOLVES, 5, &[state.character.id]).unwrap();
            acquire(&mut state.locks, RoamerId(2), 6, &[OTHER]).unwrap();
        })
        .await
        .unwrap();
    finish_battle(&f.store, f.clock.clone(), end(5), |_| {})
        .await
        .unwrap();
    let (mine, theirs) = f
        .store
        .run(|state| {
            (
                state.locks.is_locked(WOLVES),
                state.locks.is_locked(RoamerId(2)),
            )
        })
        .await
        .unwrap();
    assert!(!mine, "끝난 전투의 잠금은 풀린다");
    assert!(theirs, "다른 전투의 잠금은 그대로다");
}

#[tokio::test]
async fn a_battle_that_fails_to_start_does_not_keep_the_roamer_locked() {
    let mut state = fight_world("orc_scout");
    state.contact = Some(WOLVES);
    state.engaging = true;
    assert!(prepare(&mut state).is_some());
    assert!(state.locks.is_locked(WOLVES));
    let store = WorldStore::spawn(state);
    abort_engaging(
        &store,
        vec![store.run(|state| state.roster.active()).await.unwrap()],
    )
    .await
    .unwrap();
    let (locked, engaging) = store
        .run(|state| (state.locks.is_locked(WOLVES), state.engaging))
        .await
        .unwrap();
    assert!(!locked && !engaging);
}
