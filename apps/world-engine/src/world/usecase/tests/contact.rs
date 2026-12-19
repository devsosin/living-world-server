//! 개체 접촉(SRV-50): 먼저 발견·접근 확정·기습 구분, 쿨다운 적용 범위, 재생, 접근 거절.
//! 성문 → 북쪽 숲은 2 km(게임 30 분)이고 판정은 10·20 분에 한 번씩, 30 분에 도착 판정이다.

use std::sync::Arc;

use living_world_domain::ids::{LocationId, MonsterSpeciesId};
use living_world_domain::roamer::{
    Attitude, Roamer, RoamerAnchor, RoamerId, RoamerKind, RoamerSize,
};
use living_world_domain::time::GameTime;
use living_world_protocol::{
    ActionId, BattleEndInfo, BattleId, BattleResult, EncounterSource, ErrorCode, EventBody,
    EventSeq, NearbyId, StateVersion,
};

use super::fixture::{Fixture, START, fixture, go, request};
use crate::clock::{ManualTime, ScaledClock};
use crate::world::errors::WorldError;
use crate::world::repository::{WorldStore, builtin_state};
use crate::world::types::WorldState;
use crate::world::usecase::contact::settle_battle;
use crate::world::usecase::{finish_battle, snapshot};

fn roamer(id: u32, at: &str, attitude: Attitude) -> Roamer {
    Roamer {
        id: RoamerId(id),
        kind: if attitude == Attitude::Hostile {
            RoamerKind::MonsterGroup
        } else {
            RoamerKind::Patrol
        },
        anchor: RoamerAnchor::Location {
            location: LocationId::new(at),
            radius_km: 0.0,
        },
        name: "시험 무리".to_owned(),
        species: (attitude == Attitude::Hostile).then(|| MonsterSpeciesId::new("wolf")),
        size: RoamerSize::Few,
        attitude,
        faction: None,
        respawn_at: None,
    }
}

/// 개체는 주어진 것뿐이고 경로 위험도 0 (기습 없음), 숲은 성문에서 2 km.
pub(super) fn world(seed: u64, roamers: Vec<Roamer>) -> WorldState {
    let mut state = builtin_state().unwrap();
    state.map.locations[1].point.y = 68.0;
    for route in &mut state.map.routes {
        route.danger = 0;
    }
    for region in &mut state.map.regions {
        region.danger = 0;
    }
    state.world_seed = seed;
    state.roamers = roamers;
    state
}

pub(super) fn fixture_with(state: WorldState) -> Fixture {
    let time = Arc::new(ManualTime::new());
    let clock = Arc::new(ScaledClock::new(time.clone(), GameTime(START), 6.0));
    Fixture {
        store: WorldStore::spawn(state),
        clock,
        time,
    }
}

/// 조우 이벤트의 (경위, 개체 ID).
async fn contacts(f: &Fixture) -> Vec<(Option<EncounterSource>, Option<NearbyId>)> {
    f.store
        .run(|state| {
            state
                .events
                .since(EventSeq(0))
                .into_iter()
                .filter_map(|event| match event.body {
                    EventBody::EncounterStarted {
                        source, roamer_id, ..
                    } => Some((source, roamer_id)),
                    _ => None,
                })
                .collect()
        })
        .await
        .unwrap()
}

/// 성문에서 숲으로 걸어 도착 시각까지 지나간다.
async fn walk_to_forest(f: &Fixture) {
    f.act(go("north_forest", 1, "walk")).await.unwrap();
    f.time.advance_seconds(310);
    f.settle().await;
}

/// 적대 개체가 성문에 있다: 첫 판정에서 발견되는 시드를 찾는다.
async fn noticing_seed() -> u64 {
    for seed in 0..500 {
        let f = fixture_with(world(seed, vec![roamer(1, "gate", Attitude::Hostile)]));
        walk_to_forest(&f).await;
        if !contacts(&f).await.is_empty() {
            return seed;
        }
    }
    panic!("40% 확률인데 500 시드 모두 발견하지 못했다");
}

async fn set_cooldown(f: &Fixture) {
    f.store
        .run(|state| state.encounter_cooldown_until = Some(GameTime(u64::MAX)))
        .await
        .unwrap();
}

#[tokio::test]
async fn a_hostile_group_in_range_notices_and_the_same_seed_repeats_it() {
    let seed = noticing_seed().await;
    let hostile = || vec![roamer(1, "gate", Attitude::Hostile)];
    let (a, b) = (
        fixture_with(world(seed, hostile())),
        fixture_with(world(seed, hostile())),
    );
    walk_to_forest(&a).await;
    walk_to_forest(&b).await;
    let found = contacts(&a).await;
    assert_eq!(
        found,
        [(
            Some(EncounterSource::Noticed),
            Some(NearbyId("rm_1".into()))
        )]
    );
    assert_eq!(found, contacts(&b).await);
    assert_eq!(a.version().await, b.version().await);
}

#[tokio::test]
async fn the_cooldown_skips_noticing() {
    let seed = noticing_seed().await;
    let f = fixture_with(world(seed, vec![roamer(1, "gate", Attitude::Hostile)]));
    set_cooldown(&f).await;
    walk_to_forest(&f).await;
    assert!(contacts(&f).await.is_empty());
}

#[tokio::test]
async fn a_friendly_group_never_starts_a_fight_on_its_own() {
    for seed in 0..40 {
        let f = fixture_with(world(seed, vec![roamer(1, "gate", Attitude::Friendly)]));
        walk_to_forest(&f).await;
        assert!(contacts(&f).await.is_empty());
    }
}

#[tokio::test]
async fn an_ambush_has_the_ambush_source_and_no_roamer() {
    let f = fixture();
    f.store.run(|state| state.roamers.clear()).await.unwrap();
    f.set_encounter(true).await;
    f.act(go("north_forest", 1, "a")).await.unwrap();
    f.time.advance_seconds(100);
    f.settle().await;
    assert_eq!(contacts(&f).await, [(Some(EncounterSource::Ambush), None)]);
}

#[tokio::test]
async fn approaching_confirms_contact_even_during_the_cooldown() {
    let f = fixture_with(world(1, vec![roamer(1, "north_forest", Attitude::Hostile)]));
    set_cooldown(&f).await;
    f.act(request(
        ActionId::ApproachNearby,
        Some("rm_1"),
        1,
        "approach",
    ))
    .await
    .unwrap();
    f.time.advance_seconds(310);
    f.settle().await;
    assert_eq!(
        contacts(&f).await,
        [(
            Some(EncounterSource::Approach),
            Some(NearbyId("rm_1".into()))
        )]
    );
    assert_eq!(f.store.run(|s| s.approach).await.unwrap(), None);
}

#[tokio::test]
async fn approaching_a_friendly_group_ends_in_a_meeting_line_without_a_fight() {
    let f = fixture_with(world(
        1,
        vec![roamer(1, "north_forest", Attitude::Friendly)],
    ));
    f.act(request(
        ActionId::ApproachNearby,
        Some("rm_1"),
        1,
        "approach",
    ))
    .await
    .unwrap();
    f.time.advance_seconds(310);
    f.settle().await;
    assert!(contacts(&f).await.is_empty());
    let met = f
        .store
        .run(|state| {
            state.events.since(EventSeq(0)).into_iter().any(|event| {
                matches!(event.body, EventBody::Narration(n) if n.variant.as_deref() == Some("meeting"))
            })
        })
        .await
        .unwrap();
    assert!(met);
    assert_eq!(f.version().await, StateVersion(3), "출발·도착뿐이다");
}

#[tokio::test]
async fn the_approach_ends_when_the_move_is_cancelled() {
    let f = fixture_with(world(1, vec![roamer(1, "north_forest", Attitude::Hostile)]));
    set_cooldown(&f).await;
    f.act(request(
        ActionId::ApproachNearby,
        Some("rm_1"),
        1,
        "approach",
    ))
    .await
    .unwrap();
    assert_eq!(
        f.store.run(|s| s.approach).await.unwrap(),
        Some(RoamerId(1))
    );
    f.act(request(ActionId::CancelMove, None, 2, "stop"))
        .await
        .unwrap();
    assert_eq!(f.store.run(|s| s.approach).await.unwrap(), None);
}

async fn rejected(f: &Fixture, target: Option<&str>) -> ErrorCode {
    let error = f
        .act(request(ActionId::ApproachNearby, target, 1, "x"))
        .await
        .unwrap_err();
    let WorldError::Rejected(rejected) = error else {
        panic!("거절이어야 한다");
    };
    rejected.code
}

#[tokio::test]
async fn approaching_something_unseen_is_target_not_found() {
    // 개체가 지각 범위(최대 8 km, 흔적은 12 km) 밖에 있다.
    let mut far = roamer(1, "north_forest", Attitude::Hostile);
    far.anchor = RoamerAnchor::Location {
        location: LocationId::new("north_forest"),
        radius_km: 0.0,
    };
    let mut state = world(1, vec![far]);
    state.map.locations[1].point.y = 20.0;
    let f = fixture_with(state);
    assert_eq!(rejected(&f, Some("rm_1")).await, ErrorCode::TargetNotFound);
    assert_eq!(
        rejected(&f, Some("rm_404")).await,
        ErrorCode::TargetNotFound
    );
    assert_eq!(
        rejected(&f, Some("loc_north_forest")).await,
        ErrorCode::TargetNotFound
    );
    assert_eq!(rejected(&f, None).await, ErrorCode::InvalidAction);
}

#[tokio::test]
async fn approach_nearby_is_offered_only_while_something_can_be_approached() {
    let near = fixture_with(world(1, vec![roamer(1, "north_forest", Attitude::Hostile)]));
    let ids = snapshot(&near.store, near.clock.clone(), Default::default())
        .await
        .unwrap()
        .available_actions;
    assert!(ids.contains(&ActionId::ApproachNearby), "{ids:?}");
    let empty = fixture_with(world(1, Vec::new()));
    let ids = snapshot(&empty.store, empty.clock.clone(), Default::default())
        .await
        .unwrap()
        .available_actions;
    assert!(!ids.contains(&ActionId::ApproachNearby), "{ids:?}");
}

#[tokio::test]
async fn a_defeated_group_vanishes_and_returns_after_six_game_hours() {
    let mut state = world(1, vec![roamer(1, "north_forest", Attitude::Hostile)]);
    state.contact = Some(RoamerId(1));
    let now = GameTime(START);
    settle_battle(&mut state, true, now);
    assert_eq!(state.contact, None);
    let gone = &state.roamers[0];
    assert!(!gone.alive_at(GameTime(now.0 + 6 * 3_600 - 1)));
    assert!(gone.alive_at(GameTime(now.0 + 6 * 3_600)));
}

#[tokio::test]
async fn fleeing_or_losing_keeps_the_group() {
    let mut state = world(1, vec![roamer(1, "north_forest", Attitude::Hostile)]);
    state.contact = Some(RoamerId(1));
    settle_battle(&mut state, false, GameTime(START));
    assert_eq!(state.roamers[0].respawn_at, None);
    assert_eq!(state.contact, None);
}

fn end(result: BattleResult) -> BattleEndInfo {
    BattleEndInfo {
        battle_id: BattleId(1),
        tick: 10,
        result,
        tamed: Vec::new(),
        unit_records: Vec::new(),
        place: None,
        replay_available: false,
        party: None,
    }
}

#[tokio::test]
async fn finishing_a_won_battle_through_the_world_removes_the_group() {
    let f = fixture_with(world(1, vec![roamer(1, "north_forest", Attitude::Hostile)]));
    f.store
        .run(|state| state.contact = Some(RoamerId(1)))
        .await
        .unwrap();
    let won = BattleResult::Victory {
        experience: 1,
        boss_experience: 0,
        gold: 1,
        drops: Vec::new(),
    };
    finish_battle(&f.store, f.clock.clone(), end(won), |_| {})
        .await
        .unwrap();
    let respawn = f.store.run(|s| s.roamers[0].respawn_at).await.unwrap();
    assert_eq!(respawn, Some(GameTime(START + 6 * 3_600)));

    let g = fixture_with(world(1, vec![roamer(1, "north_forest", Attitude::Hostile)]));
    g.store
        .run(|state| state.contact = Some(RoamerId(1)))
        .await
        .unwrap();
    finish_battle(&g.store, g.clock.clone(), end(BattleResult::Fled), |_| {})
        .await
        .unwrap();
    assert_eq!(
        g.store.run(|s| s.roamers[0].respawn_at).await.unwrap(),
        None
    );
}

#[tokio::test]
async fn the_battle_end_event_carries_where_it_happened() {
    use living_world_protocol::{EventBody, EventSeq};

    let f = fixture_with(world(1, vec![roamer(1, "north_forest", Attitude::Hostile)]));
    finish_battle(&f.store, f.clock.clone(), end(BattleResult::Fled), |_| {})
        .await
        .unwrap();
    let events = f
        .store
        .run(|state| state.events.since(EventSeq(0)))
        .await
        .unwrap();
    let ended = events
        .iter()
        .find(|event| matches!(event.body, EventBody::BattleEnded(_)))
        .unwrap();
    let EventBody::BattleEnded(info) = &ended.body else {
        unreachable!()
    };
    let place = info.place.as_ref().expect("전투 장소");
    assert!(place.region.is_some());
    assert!(ended.text.contains("장소: "), "{}", ended.text);
}
