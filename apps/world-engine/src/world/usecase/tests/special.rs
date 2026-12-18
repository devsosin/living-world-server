//! 특수 행동 (design/29 3.1, D-099): 흔적 지점 닿음·입구 도착이 `special_actions` 로 한 번만 알려지고, 떠나거나
//! 만료되면 사라진다. 항목의 행동은 항상 `available_actions` 에 있다.

use living_world_domain::character::Character;
use living_world_domain::ids::LocationId;
use living_world_domain::map::MapPoint;
use living_world_domain::time::Position;
use living_world_protocol::{ActionId, EventBody, EventSeq, SpecialActionKind};

use super::fixture::{Fixture, fixture};
use crate::world::usecase::snapshot;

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

async fn offered(fx: &Fixture) -> usize {
    fx.store
        .run(|state| {
            state
                .events
                .since(EventSeq(0))
                .iter()
                .filter(|event| matches!(event.body, EventBody::SpecialActionOffered { .. }))
                .count()
        })
        .await
        .unwrap()
}

/// 체인 첫 지점에 닿았지만 자동 발견으로 드러난 것이라 `hidden` 이다.
async fn at_hidden_first_point(fx: &Fixture) {
    fx.store
        .run(|state| {
            state.character.exploration = Default::default();
            let trail = state.catalog.trails[0].id.clone();
            state.character.exploration.entry_mut(&trail).exposed = true;
        })
        .await
        .unwrap();
    stand_at(fx, 28.2, 62.0).await;
}

#[tokio::test]
async fn reaching_an_exposed_waypoint_offers_one_hidden_special_action() {
    let fx = fixture();
    at_hidden_first_point(&fx).await;
    let snap = snapshot(&fx.store, fx.clock.clone(), Default::default())
        .await
        .unwrap();
    assert_eq!(snap.special_actions.len(), 1);
    let action = &snap.special_actions[0];
    assert_eq!(action.kind, SpecialActionKind::Hidden);
    assert_eq!(action.action_id, ActionId::InvestigateSign);
    assert_eq!(action.target_id.as_deref(), Some("tr_trail_mine_1"));
    assert!(action.expires_at_seconds.is_some());
    // 불변식: 항목의 행동은 available_actions 에도 있다.
    assert!(snap.available_actions.contains(&action.action_id));
    // 이벤트는 새 항목에만 한 번.
    assert_eq!(offered(&fx).await, 1);
    snapshot(&fx.store, fx.clock.clone(), Default::default())
        .await
        .unwrap();
    assert_eq!(offered(&fx).await, 1);
}

#[tokio::test]
async fn an_ordinary_visible_waypoint_is_a_discovery_and_a_far_one_is_not_offered() {
    let fx = fixture();
    stand_at(&fx, 28.2, 62.0).await; // fixture 는 체인이 이미 드러난 상태
    fx.store
        .run(|state| state.character.exploration = Default::default())
        .await
        .unwrap();
    // 드러나지 않은 체인에는 후보가 없다.
    let hidden = snapshot(&fx.store, fx.clock.clone(), Default::default())
        .await
        .unwrap();
    assert!(hidden.special_actions.is_empty());
    fx.store
        .run(|state| {
            let trail = state.catalog.trails[0].id.clone();
            state.character.exploration.entry_mut(&trail).exposed = true;
        })
        .await
        .unwrap();
    stand_at(&fx, 28.2, 63.0).await; // 1 km 떨어짐: 0.5 km 밖
    let far = snapshot(&fx.store, fx.clock.clone(), Default::default())
        .await
        .unwrap();
    assert!(far.special_actions.is_empty());
}

#[tokio::test]
async fn leaving_removes_the_item_and_coming_back_offers_it_again() {
    let fx = fixture();
    at_hidden_first_point(&fx).await;
    snapshot(&fx.store, fx.clock.clone(), Default::default())
        .await
        .unwrap();
    stand_at(&fx, 28.2, 70.0).await;
    let away = snapshot(&fx.store, fx.clock.clone(), Default::default())
        .await
        .unwrap();
    assert!(away.special_actions.is_empty());
    stand_at(&fx, 28.2, 62.0).await;
    let back = snapshot(&fx.store, fx.clock.clone(), Default::default())
        .await
        .unwrap();
    assert_eq!(back.special_actions.len(), 1);
    assert_eq!(offered(&fx).await, 2);
}

#[tokio::test]
async fn an_expired_item_is_offered_again_once_per_expiry_while_the_condition_holds() {
    let fx = fixture();
    at_hidden_first_point(&fx).await;
    let first = snapshot(&fx.store, fx.clock.clone(), Default::default())
        .await
        .unwrap();
    let expires = first.special_actions[0].expires_at_seconds.unwrap();
    // 만료 전에 몇 번을 읽어도 알림은 한 번이다.
    fx.time.advance_seconds(60);
    snapshot(&fx.store, fx.clock.clone(), Default::default())
        .await
        .unwrap();
    assert_eq!(offered(&fx).await, 1);
    // 게임 3시간 = 실제 30분(6배속): 만료돼 같은 자리에서 한 번 다시 알린다.
    fx.time.advance_seconds(30 * 60);
    let later = snapshot(&fx.store, fx.clock.clone(), Default::default())
        .await
        .unwrap();
    assert!(later.clock.game_time_seconds > expires);
    assert_eq!(later.special_actions.len(), 1);
    assert!(later.special_actions[0].expires_at_seconds.unwrap() > expires);
    assert_eq!(offered(&fx).await, 2, "만료마다 한 번 다시 알린다");
    snapshot(&fx.store, fx.clock.clone(), Default::default())
        .await
        .unwrap();
    assert_eq!(offered(&fx).await, 2, "다시 알린 뒤 중복은 없다");
    assert!(later.available_actions.contains(&ActionId::InvestigateSign));
}

#[tokio::test]
async fn arriving_at_a_discovered_entrance_offers_enter_dungeon() {
    let fx = fixture();
    fx.store
        .run(|state| {
            state
                .character
                .discovered_places
                .push(LocationId::new("hidden_abandoned_mine"));
        })
        .await
        .unwrap();
    stand_at(&fx, 18.2, 52.0).await;
    let snap = snapshot(&fx.store, fx.clock.clone(), Default::default())
        .await
        .unwrap();
    let action = snap
        .special_actions
        .iter()
        .find(|a| a.action_id == ActionId::EnterDungeon)
        .expect("입구 도착");
    assert_eq!(action.kind, SpecialActionKind::Discovery);
    assert_eq!(action.target_id.as_deref(), Some("abandoned_mine"));
    assert!(snap.available_actions.contains(&ActionId::EnterDungeon));
    assert_eq!(offered(&fx).await, 1);
}

#[tokio::test]
async fn the_offer_record_survives_a_save_and_load() {
    // 알린 기록은 캐릭터 문서에 들어 있어 복원해도 같은 값이다 (재시작 뒤 재알림 없음).
    let fx = fixture();
    at_hidden_first_point(&fx).await;
    snapshot(&fx.store, fx.clock.clone(), Default::default())
        .await
        .unwrap();
    let json = fx
        .store
        .run(|state| serde_json::to_string(&state.character).unwrap())
        .await
        .unwrap();
    let restored: Character = serde_json::from_str(&json).unwrap();
    assert_eq!(restored.special_offers.len(), 1);
}
