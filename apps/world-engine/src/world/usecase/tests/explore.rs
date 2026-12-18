//! 자동 발견 (design/29 6, D-073 C): 시간 경과로 게이지가 오르고, 2·4·6 에서 힌트·방위·흔적이 드러난다.

use living_world_domain::character::SkillProgress;
use living_world_domain::ids::{SkillId, TrailId};
use living_world_domain::map::MapPoint;
use living_world_domain::time::Position;
use living_world_protocol::{EventBody, EventSeq};

use super::fixture::{Fixture, fixture};
use crate::world::usecase::snapshot;

const MINE_1: &str = "tr_trail_mine_1";
const TRAIL: &str = "trail_mine";
/// 게임 10분 = 실제 100초 (6배속).
const TICK_REAL_SECONDS: u64 = 100;

/// 체인 첫 지점 근처에 서고, 체인이 아직 드러나지 않은 상태로 만든다.
async fn stand_near_hidden_chain(fx: &Fixture, x: f64, y: f64) {
    fx.store
        .run(move |state| {
            state.character.exploration = Default::default();
            state.character.position = Position::AtPoint {
                point: MapPoint { x, y },
            };
        })
        .await
        .unwrap();
}

async fn tick(fx: &Fixture) {
    fx.time.advance_seconds(TICK_REAL_SECONDS);
    fx.settle().await;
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

fn hints(bodies: &[EventBody]) -> Vec<u8> {
    bodies
        .iter()
        .filter_map(|body| match body {
            EventBody::ExplorationHint { step, .. } => Some(*step),
            _ => None,
        })
        .collect()
}

async fn nearby_has_chain(fx: &Fixture) -> bool {
    snapshot(&fx.store, fx.clock.clone(), Default::default())
        .await
        .unwrap()
        .nearby
        .is_some_and(|view| view.entries.iter().any(|entry| entry.id.0 == MINE_1))
}

async fn gauge(fx: &Fixture) -> u32 {
    fx.store
        .run(|state| state.character.exploration.gauge(&TrailId::new(TRAIL)))
        .await
        .unwrap()
}

#[tokio::test]
async fn standing_still_reveals_hints_then_the_sign_exactly_once() {
    let fx = fixture();
    stand_near_hidden_chain(&fx, 28.2, 62.0).await;
    assert!(!nearby_has_chain(&fx).await, "노출 전에는 보이지 않는다");
    let mut revealed_at = None;
    for number in 1..=8 {
        tick(&fx).await;
        if revealed_at.is_none() && nearby_has_chain(&fx).await {
            revealed_at = Some(number);
        }
    }
    let revealed_at = revealed_at.expect("게이지 6 에서 흔적이 나타난다");
    assert!((3..=6).contains(&revealed_at), "{revealed_at}");
    let log = bodies(&fx).await;
    assert_eq!(hints(&log), vec![1, 2], "단계 힌트는 한 번씩");
    // 같은 칸에 더 머물러도 같은 체인이 다시 나타나지 않는다.
    for _ in 0..6 {
        tick(&fx).await;
    }
    assert_eq!(hints(&bodies(&fx).await), vec![1, 2]);
    assert_eq!(gauge(&fx).await, 0);
    assert!(nearby_has_chain(&fx).await);
}

#[tokio::test]
async fn the_snapshot_shows_only_the_hint_result_never_the_gauge() {
    let fx = fixture();
    stand_near_hidden_chain(&fx, 28.2, 62.0).await;
    let mut seen = None;
    for _ in 0..6 {
        tick(&fx).await;
        let snap = snapshot(&fx.store, fx.clock.clone(), Default::default())
            .await
            .unwrap();
        if let Some(view) = snap.exploration {
            let json = serde_json::to_string(&view).unwrap();
            assert!(!json.contains("gauge"), "{json}");
            seen = view.hint;
            break;
        }
    }
    assert!(seen.is_some_and(|hint| hint.step >= 1));
}

#[tokio::test]
async fn far_from_the_chain_the_gauge_does_not_move() {
    let fx = fixture();
    stand_near_hidden_chain(&fx, 90.0, 10.0).await;
    for _ in 0..10 {
        tick(&fx).await;
    }
    assert_eq!(gauge(&fx).await, 0);
    assert!(hints(&bodies(&fx).await).is_empty());
}

#[tokio::test]
async fn offline_time_does_not_raise_the_gauge() {
    let fx = fixture();
    stand_near_hidden_chain(&fx, 28.2, 62.0).await;
    // 한 번에 게임 10시간이 지난 뒤 처음 처리한다 (재시작 따라잡기와 같은 경로).
    fx.time.advance_seconds(100 * 60);
    fx.settle().await;
    assert_eq!(gauge(&fx).await, 0);
    // 이후에는 다시 한 주기씩 오른다.
    tick(&fx).await;
    assert!(gauge(&fx).await >= 1);
}

#[tokio::test]
async fn the_same_world_gives_the_same_discovery_events() {
    let run = || async {
        let fx = fixture();
        stand_near_hidden_chain(&fx, 28.2, 62.0).await;
        for _ in 0..8 {
            tick(&fx).await;
        }
        let log = bodies(&fx).await;
        serde_json::to_string(&log).unwrap()
    };
    assert_eq!(run().await, run().await);
}

#[tokio::test]
async fn a_chain_needing_more_tracking_than_the_character_has_is_ignored() {
    // 고대 지하 묘지 체인(던전 권장 레벨 7 → 필요 추적 숙련 2): 숙련 0 에서는 오르지도 힌트도 없다 (D-100).
    let fx = fixture();
    stand_near_hidden_chain(&fx, 30.0, 57.2).await;
    fx.store
        .run(|state| state.character.skill_progress.clear())
        .await
        .unwrap();
    for _ in 0..8 {
        tick(&fx).await;
    }
    let crypt = TrailId::new("trail_crypt");
    let untouched = fx
        .store
        .run(move |state| state.character.exploration.gauge(&crypt))
        .await
        .unwrap();
    assert_eq!(untouched, 0);
    assert!(hints(&bodies(&fx).await).is_empty());
    fx.store
        .run(|state| {
            state.character.skill_progress.push(SkillProgress {
                skill: SkillId::new("tracking"),
                counter: 10,
            });
        })
        .await
        .unwrap();
    for _ in 0..6 {
        tick(&fx).await;
    }
    assert_eq!(hints(&bodies(&fx).await), vec![1, 2]);
}

#[tokio::test]
async fn a_chain_already_exposed_stays_visible_when_the_mastery_is_below_the_requirement() {
    // 옛 저장본: 조건이 생기기 전에 이미 드러난 체인은 그대로 보인다.
    let fx = fixture();
    stand_near_hidden_chain(&fx, 30.0, 57.2).await;
    fx.store
        .run(|state| {
            state.character.skill_progress.clear();
            state
                .character
                .exploration
                .entry_mut(&TrailId::new("trail_crypt"))
                .exposed = true;
        })
        .await
        .unwrap();
    assert!(
        snapshot(&fx.store, fx.clock.clone(), Default::default())
            .await
            .unwrap()
            .nearby
            .is_some_and(|view| view.entries.iter().any(|e| e.id.0 == "tr_trail_crypt_1"))
    );
}
