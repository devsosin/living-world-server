//! 흔적 조사 (design/22): 체인 단서·힌트, 정찰 발견·숙련, 반경 배율, 간격·중복 거절, 일반 흔적.

use living_world_domain::ids::SkillId;
use living_world_domain::map::MapPoint;
use living_world_domain::time::Position;
use living_world_protocol::{ActionId, ErrorCode, EventBody, EventSeq};

use super::fixture::{Fixture, fixture, request};
use crate::world::errors::WorldError;
use crate::world::usecase::snapshot;

const MINE_1: &str = "tr_trail_mine_1";
const MINE_2: &str = "tr_trail_mine_2";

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

fn code(result: Result<(), WorldError>) -> ErrorCode {
    match result {
        Err(WorldError::Rejected(error)) => error.code,
        other => panic!("거절이어야 한다: {other:?}"),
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

async fn scouting_counter(fx: &Fixture) -> Option<u32> {
    fx.store
        .run(|state| {
            state
                .character
                .skill_progress
                .iter()
                .find(|p| p.skill.0 == "scouting")
                .map(|p| p.counter)
        })
        .await
        .unwrap()
}

#[tokio::test]
async fn the_first_waypoint_shows_as_a_sign_and_investigating_it_gives_a_clue_and_a_hint() {
    let fx = fixture();
    stand_at(&fx, 28.2, 62.0).await;
    let snap = snapshot(&fx.store, fx.clock.clone(), Default::default())
        .await
        .unwrap();
    let entry = snap
        .nearby
        .unwrap()
        .entries
        .into_iter()
        .find(|entry| entry.id.0 == MINE_1)
        .expect("체인 흔적");
    assert_eq!(format!("{:?}", entry.kind), "Sign");
    assert!(snap.available_actions.contains(&ActionId::InvestigateSign));

    investigate(&fx, MINE_1, "i1").await.unwrap();
    let events = bodies(&fx).await;
    let progressed = events
        .iter()
        .find_map(|body| match body {
            EventBody::TrailProgressed {
                trail_id,
                clues,
                needed,
                hint,
            } => Some((trail_id.0.clone(), *clues, *needed, *hint)),
            _ => None,
        })
        .expect("trail_progressed");
    assert_eq!(
        (progressed.0.as_str(), progressed.1, progressed.2),
        ("trail_mine", 1, 3)
    );
    assert!(progressed.3.is_some_and(|hint| hint.distance_km > 0.0));
    // 첫 조사로 정찰이 발견되고, 체인 단서라 숙련 카운터가 1 오른다.
    assert!(
        events.iter().any(
            |body| matches!(body, EventBody::SkillDiscovered { skill } if skill.0 == "scouting")
        )
    );
    assert_eq!(scouting_counter(&fx).await, Some(1));
    // 스냅샷 places 에 진행이 보인다.
    let places = snapshot(&fx.store, fx.clock.clone(), Default::default())
        .await
        .unwrap()
        .places
        .expect("places");
    assert_eq!((places.trails[0].clues, places.trails[0].needed), (1, 3));
}

#[tokio::test]
async fn the_same_waypoint_is_not_counted_twice_and_the_clock_blocks_other_actions() {
    let fx = fixture();
    stand_at(&fx, 28.2, 62.0).await;
    investigate(&fx, MINE_1, "i1").await.unwrap();
    // 조사 중에는 다시 조사할 수 없고, 끝난 뒤에도 같은 지점은 이미 다음 지점으로 넘어가 보이지 않는다.
    assert_eq!(
        code(investigate(&fx, MINE_1, "i2").await),
        ErrorCode::InvalidAction
    );
    fx.time.advance_seconds(400);
    assert_eq!(
        code(investigate(&fx, MINE_1, "i3").await),
        ErrorCode::NothingToInvestigate
    );
    assert_eq!(scouting_counter(&fx).await, Some(1));
    // 조사 20분 동안에도 쉬기는 거절되고, 이동은 받아들여져 조사를 끝낸다 (새로 조사해 시계를 건다).
    stand_at(&fx, 22.2, 58.0).await;
    investigate(&fx, MINE_2, "i4").await.unwrap();
    let version = fx.version().await.0;
    assert_eq!(
        code(fx.act(request(ActionId::Rest, None, version, "r1")).await),
        ErrorCode::InvalidAction
    );
    let mut go = request(ActionId::MoveToPoint, None, version, "m1");
    go.target = Some(MapPoint { x: 28.0, y: 63.0 });
    fx.act(go).await.unwrap();
    let left = fx
        .store
        .run(|state| state.investigating_until)
        .await
        .unwrap();
    assert_eq!(left, None, "이동하면 조사가 끝난다");
}

#[tokio::test]
async fn the_next_waypoint_needs_distance_and_a_thirty_minute_gap() {
    let fx = fixture();
    stand_at(&fx, 28.2, 62.0).await;
    investigate(&fx, MINE_1, "i1").await.unwrap();
    // 두 번째 지점은 멀리 있어 보이지 않으면 거절, 가까이 가도 간격 전이면 거절.
    stand_at(&fx, 22.2, 58.0).await;
    fx.time.advance_seconds(60); // 게임 6분
    assert_eq!(
        code(investigate(&fx, MINE_2, "i2").await),
        ErrorCode::InvalidAction
    );
    fx.time.advance_seconds(300); // 게임 30분 이상
    investigate(&fx, MINE_2, "i3").await.unwrap();
    assert_eq!(scouting_counter(&fx).await, Some(2));
}

#[tokio::test]
async fn a_waypoint_out_of_reach_is_not_investigable() {
    let fx = fixture();
    stand_at(&fx, 28.2, 62.0).await;
    investigate(&fx, MINE_1, "i1").await.unwrap();
    fx.time.advance_seconds(400);
    // 지점 2 가 보이는 거리이지만 0.5 km 밖.
    stand_at(&fx, 23.5, 58.0).await;
    assert_eq!(
        code(investigate(&fx, MINE_2, "i2").await),
        ErrorCode::NothingToInvestigate
    );
}

#[tokio::test]
async fn an_unknown_target_is_rejected() {
    let fx = fixture();
    assert_eq!(
        code(investigate(&fx, "tr_nowhere_1", "i1").await),
        ErrorCode::NothingToInvestigate
    );
    assert_eq!(scouting_counter(&fx).await, None);
}

#[tokio::test]
async fn scouting_mastery_widens_the_perception_radius() {
    let fx = fixture();
    let before = snapshot(&fx.store, fx.clock.clone(), Default::default())
        .await
        .unwrap()
        .nearby
        .unwrap()
        .radius_km;
    fx.store
        .run(|state| {
            let id = SkillId::new("scouting");
            state.character.discover_skill(id.clone());
            let progress = state
                .character
                .skill_progress
                .iter_mut()
                .find(|p| p.skill == id)
                .unwrap();
            progress.counter = 150; // 숙련 5
        })
        .await
        .unwrap();
    let after = snapshot(&fx.store, fx.clock.clone(), Default::default())
        .await
        .unwrap()
        .nearby
        .unwrap()
        .radius_km;
    assert!((after / before - 1.5).abs() < 1e-6, "{before} → {after}");
}

#[tokio::test]
async fn investigating_the_same_world_twice_gives_the_same_result() {
    let run = || async {
        let fx = fixture();
        stand_at(&fx, 28.2, 62.0).await;
        investigate(&fx, MINE_1, "i1").await.unwrap();
        bodies(&fx).await
    };
    assert_eq!(run().await, run().await);
}
