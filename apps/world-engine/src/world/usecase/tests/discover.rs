//! 숨은 장소 발견 (design/22, D-031): 3지점 체인 → `place_discovered`, 발견 전 이동 거절·후 허용, 입구 스냅샷.

use living_world_domain::ids::SkillId;
use living_world_domain::map::MapPoint;
use living_world_domain::time::Position;
use living_world_protocol::{ActionId, ActionRequest, EventBody, EventSeq};

use super::fixture::{Fixture, fixture, request};
use crate::world::errors::WorldError;
use crate::world::usecase::snapshot;

const MINE: [(f64, f64); 3] = [(28.2, 62.0), (22.2, 58.0), (19.2, 54.0)];
const HIDDEN: &str = "hidden_abandoned_mine";

async fn stand_at(fx: &Fixture, x: f64, y: f64) {
    fx.store
        .run(move |state| {
            state.character.position = Position::AtPoint {
                point: MapPoint { x, y },
            };
        })
        .await
        .unwrap();
}

async fn investigate(fx: &Fixture, target: &str, key: &str) -> Result<(), WorldError> {
    let version = fx.version().await.0;
    fx.act(request(
        ActionId::InvestigateSign,
        Some(target),
        version,
        key,
    ))
    .await
}

/// 체인 하나를 끝까지 조사한다 (지점마다 서고 간격을 둔다).
async fn follow_mine(fx: &Fixture) {
    for (i, (x, y)) in MINE.iter().enumerate() {
        stand_at(fx, *x, *y).await;
        investigate(fx, &format!("tr_trail_mine_{}", i + 1), &format!("c{i}"))
            .await
            .unwrap();
        fx.time.advance_seconds(400);
    }
}

async fn bodies(fx: &Fixture) -> Vec<EventBody> {
    fx.store
        .run(|state| {
            state
                .events
                .since(EventSeq(0))
                .into_iter()
                .map(|event| event.body)
                .collect()
        })
        .await
        .unwrap()
}

fn move_to(version: u64, target: &str, key: &str) -> ActionRequest {
    request(ActionId::MoveToLocation, Some(target), version, key)
}

#[tokio::test]
async fn the_third_clue_reveals_the_entrance_once() {
    let fx = fixture();
    follow_mine(&fx).await;
    let events = bodies(&fx).await;
    let found: Vec<_> = events
        .iter()
        .filter_map(|body| match body {
            EventBody::PlaceDiscovered { place } => Some(place.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].id.0, HIDDEN);
    // 완주한 체인은 더 조사되지 않고 중복 발견도 없다.
    assert!(investigate(&fx, "tr_trail_mine_3", "again").await.is_err());
    assert_eq!(
        bodies(&fx)
            .await
            .iter()
            .filter(|b| matches!(b, EventBody::PlaceDiscovered { .. }))
            .count(),
        1
    );
    let snap = snapshot(&fx.store, fx.clock.clone(), Default::default())
        .await
        .unwrap();
    let places = snap.places.expect("places");
    assert_eq!(places.discovered_places[0].id.0, HIDDEN);
    assert!(places.trails.is_empty());
}

#[tokio::test]
async fn an_undiscovered_place_cannot_be_travelled_to_but_a_discovered_one_can() {
    let fx = fixture();
    let version = fx.version().await.0;
    let result = fx.act(move_to(version, HIDDEN, "m0")).await;
    assert!(matches!(result, Err(WorldError::Rejected(_))), "{result:?}");
    follow_mine(&fx).await;
    stand_at(&fx, 26.0, 62.0).await;
    let version = fx.version().await.0;
    fx.act(move_to(version, HIDDEN, "m1")).await.unwrap();
    let travelling = fx.store.run(|state| state.travel.is_some()).await.unwrap();
    assert!(travelling);
}

#[tokio::test]
async fn standing_at_a_discovered_entrance_lists_the_dungeon() {
    let fx = fixture();
    let before = snapshot(&fx.store, fx.clock.clone(), Default::default())
        .await
        .unwrap();
    assert!(before.dungeon_entrances.is_empty());
    follow_mine(&fx).await;
    stand_at(&fx, 18.2, 52.0).await;
    let snap = snapshot(&fx.store, fx.clock.clone(), Default::default())
        .await
        .unwrap();
    assert_eq!(snap.dungeon_entrances.len(), 1);
    assert_eq!(snap.dungeon_entrances[0].dungeon_id.0, "abandoned_mine");
    assert_eq!(snap.dungeon_entrances[0].recommended_level, 2);
    stand_at(&fx, 25.0, 52.0).await;
    let away = snapshot(&fx.store, fx.clock.clone(), Default::default())
        .await
        .unwrap();
    assert!(away.dungeon_entrances.is_empty());
}

#[tokio::test]
async fn finishing_a_chain_with_scouting_two_discovers_tracking() {
    let fx = fixture();
    fx.store
        .run(|state| {
            let id = SkillId::new("scouting");
            state.character.discover_skill(id.clone());
            state
                .character
                .skill_progress
                .iter_mut()
                .find(|p| p.skill == id)
                .unwrap()
                .counter = 10; // 숙련 2
        })
        .await
        .unwrap();
    follow_mine(&fx).await;
    let discovered: Vec<String> = bodies(&fx)
        .await
        .into_iter()
        .filter_map(|body| match body {
            EventBody::SkillDiscovered { skill } => Some(skill.0),
            _ => None,
        })
        .collect();
    assert_eq!(discovered, ["tracking"]);
}

#[tokio::test]
async fn tracking_three_needs_only_two_clues() {
    let fx = fixture();
    fx.store
        .run(|state| {
            let id = SkillId::new("tracking");
            state.character.discover_skill(id.clone());
            state
                .character
                .skill_progress
                .iter_mut()
                .find(|p| p.skill == id)
                .unwrap()
                .counter = 30; // 숙련 3
        })
        .await
        .unwrap();
    for (i, (x, y)) in MINE.iter().take(2).enumerate() {
        stand_at(&fx, *x, *y).await;
        investigate(&fx, &format!("tr_trail_mine_{}", i + 1), &format!("c{i}"))
            .await
            .unwrap();
        fx.time.advance_seconds(400);
    }
    assert!(
        bodies(&fx)
            .await
            .iter()
            .any(|b| matches!(b, EventBody::PlaceDiscovered { .. }))
    );
}

#[tokio::test]
async fn the_same_seed_gives_the_same_chain_events() {
    let (a, b) = (fixture(), fixture());
    follow_mine(&a).await;
    follow_mine(&b).await;
    assert_eq!(bodies(&a).await, bodies(&b).await);
}
