//! 자동 발견 시나리오 (SRV-139, D-073 C·D-097~D-100): 시간 경과 → 힌트 → 흔적 → 조사 3회 → 던전 발견 → 입구 도착.
//! 같은 자리의 체인 하나는 추적 숙련이 모자라 무시되다가 숙련이 오르면 열린다.
//! 체인 `trail_mine`(폐광, 권장 레벨 2, 필요 숙련 0)과 `trail_crypt`(고대 지하 묘지, 권장 레벨 7, 필요 숙련 2).

use living_world_domain::character::SkillProgress;
use living_world_domain::ids::{SkillId, TrailId};
use living_world_domain::map::MapPoint;
use living_world_domain::time::Position;
use living_world_protocol::{ActionId, EventBody, EventSeq, SpecialActionKind};
use living_world_rules::trail::TrailIndex;

use super::fixture::{Fixture, fixture, request};
use crate::world::usecase::snapshot;

const MINE: &str = "trail_mine";
const CRYPT: &str = "trail_crypt";
/// 묘지 체인 첫 지점을 폐광 첫 지점(28,62) 가까이로 옮긴다: 아침 숲 흔적 지각 반경이 2.5 km 라
/// 원래 자리(30,57)로는 두 체인이 한 반경에 들지 않는다 (시험 배치).
const CRYPT_FIRST: MapPoint = MapPoint { x: 30.0, y: 60.0 };
/// 두 체인 첫 지점의 가운데: 둘 다 흔적 지각 반경 안이다.
const SHARED: (f64, f64) = (29.0, 61.0);
const MINE_WAYPOINTS: [(&str, f64, f64); 3] = [
    ("tr_trail_mine_1", 28.0, 62.0),
    ("tr_trail_mine_2", 22.0, 58.0),
    ("tr_trail_mine_3", 19.0, 54.0),
];
const ENTRANCE: (f64, f64) = (18.0, 52.0);
/// 게임 10분 = 실제 100초 (6배속).
const TICK_REAL_SECONDS: u64 = 100;

async fn stand_at(fx: &Fixture, (x, y): (f64, f64)) {
    fx.store
        .run(move |state| {
            state.character.position = Position::AtPoint {
                point: MapPoint { x, y },
            };
        })
        .await
        .unwrap();
}

async fn tick(fx: &Fixture, times: u32) {
    for _ in 0..times {
        fx.time.advance_seconds(TICK_REAL_SECONDS);
        fx.settle().await;
    }
}

async fn gauge(fx: &Fixture, trail: &str) -> u32 {
    let id = TrailId::new(trail);
    fx.store
        .run(move |state| state.character.exploration.gauge(&id))
        .await
        .unwrap()
}

async fn exposed(fx: &Fixture, trail: &str) -> bool {
    let id = TrailId::new(trail);
    fx.store
        .run(move |state| state.character.exploration.is_exposed(&id))
        .await
        .unwrap()
}

async fn tracking(fx: &Fixture) -> Option<u32> {
    fx.store
        .run(|state| state.character.mastery_of(&SkillId::new("tracking")))
        .await
        .unwrap()
}

/// 추적 숙련을 시험용으로 세운다 (없으면 깨달은 것으로 넣고, 있으면 횟수만 바꾼다).
async fn set_tracking_counter(fx: &Fixture, counter: u32) {
    fx.store
        .run(move |state| {
            let progress = &mut state.character.skill_progress;
            match progress.iter_mut().find(|p| p.skill.0 == "tracking") {
                Some(found) => found.counter = counter,
                None => progress.push(SkillProgress {
                    skill: SkillId::new("tracking"),
                    counter,
                }),
            }
        })
        .await
        .unwrap();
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

async fn hint_steps(fx: &Fixture) -> Vec<u8> {
    bodies(fx)
        .await
        .iter()
        .filter_map(|body| match body {
            EventBody::ExplorationHint { step, .. } => Some(*step),
            _ => None,
        })
        .collect()
}

async fn nearby_ids(fx: &Fixture) -> Vec<String> {
    snapshot(&fx.store, fx.clock.clone(), Default::default())
        .await
        .unwrap()
        .nearby
        .map(|view| view.entries.into_iter().map(|e| e.id.0).collect())
        .unwrap_or_default()
}

async fn investigate(fx: &Fixture, target: &str) {
    let version = fx.version().await.0;
    fx.act(request(
        ActionId::InvestigateSign,
        Some(target),
        version,
        &format!("scenario-{target}"),
    ))
    .await
    .unwrap();
}

#[tokio::test]
async fn auto_discovery_leads_to_a_dungeon_and_a_chain_above_the_mastery_opens_when_it_rises() {
    let fx = fixture();
    // 시작: 아무것도 드러나지 않았고 추적을 모른다 (숙련 0).
    fx.store
        .run(|state| {
            state.character.exploration = Default::default();
            state.character.skill_progress.clear();
            let crypt = state
                .catalog
                .trails
                .iter_mut()
                .find(|trail| trail.id.0 == CRYPT)
                .unwrap();
            crypt.waypoints[0] = CRYPT_FIRST;
            state.catalog.trail_index =
                TrailIndex::new(&state.catalog.trails, &state.catalog.dungeons);
        })
        .await
        .unwrap();
    stand_at(&fx, SHARED).await;
    assert_eq!(tracking(&fx).await, None);

    // 1. 서 있기만 해도 시간이 지나면 폐광 체인이 힌트 두 단계를 거쳐 드러난다. 묘지 체인은 숙련 부족으로 무시된다.
    tick(&fx, 8).await;
    assert!(exposed(&fx, MINE).await, "폐광 체인은 숙련 0 으로 열린다");
    assert_eq!(hint_steps(&fx).await, vec![1, 2], "힌트는 단계마다 한 번");
    assert_eq!(
        gauge(&fx, CRYPT).await,
        0,
        "묘지 체인 게이지는 오르지 않는다"
    );
    assert!(!exposed(&fx, CRYPT).await);
    let seen = nearby_ids(&fx).await;
    assert!(seen.contains(&"tr_trail_mine_1".to_owned()), "{seen:?}");
    assert!(!seen.contains(&"tr_trail_crypt_1".to_owned()), "{seen:?}");

    // 2. 첫 지점에 닿으면 특수 행동(hidden)이 알려지고, 조사 3회로 입구가 드러난다.
    for (index, (id, x, y)) in MINE_WAYPOINTS.iter().enumerate() {
        stand_at(&fx, (*x, *y)).await;
        if index == 0 {
            let snap = snapshot(&fx.store, fx.clock.clone(), Default::default())
                .await
                .unwrap();
            let offer = &snap.special_actions[0];
            assert_eq!(offer.kind, SpecialActionKind::Hidden);
            assert_eq!(offer.target_id.as_deref(), Some(*id));
        }
        investigate(&fx, id).await;
        tick(&fx, 4).await; // 조사 20분 + 지점 사이 간격 30분
    }
    let discovered = bodies(&fx)
        .await
        .iter()
        .filter(|body| matches!(body, EventBody::PlaceDiscovered { .. }))
        .count();
    assert_eq!(discovered, 1, "체인 완주로 입구가 드러난다");
    assert_eq!(tracking(&fx).await, None, "추적은 조사만으로 깨닫지 않는다");

    // 3. 추적을 모를 때도, 막 깨달은 숙련 1 에서도 묘지 체인(필요 2)은 열리지 않는다.
    stand_at(&fx, SHARED).await;
    tick(&fx, 8).await;
    assert_eq!(gauge(&fx, CRYPT).await, 0);
    set_tracking_counter(&fx, 0).await; // 숙련 1
    assert_eq!(tracking(&fx).await, Some(1));
    tick(&fx, 8).await;
    assert_eq!(gauge(&fx, CRYPT).await, 0);
    assert!(!exposed(&fx, CRYPT).await);

    // 4. 숙련이 2 로 오르면 같은 자리에서 묘지 체인이 오르기 시작해 드러난다.
    set_tracking_counter(&fx, 10).await; // 숙련 2
    assert_eq!(tracking(&fx).await, Some(2));
    tick(&fx, 8).await;
    assert!(
        exposed(&fx, CRYPT).await,
        "숙련이 오르자 묘지 체인이 열린다"
    );
    assert!(
        nearby_ids(&fx)
            .await
            .contains(&"tr_trail_crypt_1".to_owned())
    );

    // 5. 입구에 닿으면 던전 입장이 특수 행동으로 알려진다.
    stand_at(&fx, ENTRANCE).await;
    let snap = snapshot(&fx.store, fx.clock.clone(), Default::default())
        .await
        .unwrap();
    let enter = snap
        .special_actions
        .iter()
        .find(|a| a.action_id == ActionId::EnterDungeon)
        .expect("입구 도착");
    assert_eq!(enter.target_id.as_deref(), Some("abandoned_mine"));
}
