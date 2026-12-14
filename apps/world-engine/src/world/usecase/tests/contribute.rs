//! 사건 개입(`contribute_event`): 지역 판정, 식량 차감, 멱등, 오류 코드, 후보, 토벌 연결.

use living_world_domain::event::{EventOutcome, EventState};
use living_world_domain::ids::LocationId;
use living_world_domain::time::{GameTime, Position};
use living_world_protocol::{ActionId, ActionRequest, ContributionKind, ErrorCode};

use super::fixture::{Fixture, START, fixture, request};
use crate::world::errors::WorldError;
use crate::world::usecase::view;

const SIX_GAME_HOURS_REAL: u64 = 3_600;

/// 한 틱이 지나 사건이 열린 월드: 캐릭터를 `place` 에 세우고 `template` 사건의 ID 를 돌려준다.
async fn opened(place: &str, template: &'static str) -> (Fixture, String) {
    let f = fixture();
    f.time.advance_seconds(SIX_GAME_HOURS_REAL);
    f.settle().await;
    let place = LocationId::new(place);
    let id = f
        .store
        .run(move |state| {
            state.character.position = Position::AtNode { location: place };
            state.character.food = 100;
            state
                .politics
                .events
                .iter()
                .find(|e| e.template.0 == template)
                .map(|e| e.id.0.clone())
                .unwrap()
        })
        .await
        .unwrap();
    (f, id)
}

fn contribute(
    id: &str,
    kind: Option<ContributionKind>,
    amount: Option<u32>,
    version: u64,
    key: &str,
) -> ActionRequest {
    let mut request = request(ActionId::ContributeEvent, Some(id), version, key);
    request.kind = kind;
    request.amount = amount;
    request
}

async fn version(f: &Fixture) -> u64 {
    f.version().await.0
}

async fn rejection(f: &Fixture, request: ActionRequest) -> ErrorCode {
    match f.act(request).await {
        Err(WorldError::Rejected(error)) => error.code,
        other => panic!("거절이어야 한다: {other:?}"),
    }
}

async fn progress(f: &Fixture, id: &str) -> u32 {
    let id = id.to_owned();
    f.store
        .run(move |state| {
            state
                .politics
                .events
                .iter()
                .find(|e| e.id.0 == id)
                .unwrap()
                .progress
        })
        .await
        .unwrap()
}

#[tokio::test]
async fn supply_spends_food_and_moves_the_same_event() {
    let (f, id) = opened("gray_gorge", "orc_food_shortage").await;
    let before = progress(&f, &id).await;
    let v = version(&f).await;
    f.act(contribute(
        &id,
        Some(ContributionKind::Supply),
        Some(30),
        v,
        "s1",
    ))
    .await
    .unwrap();
    assert_eq!(progress(&f, &id).await, before + 30);
    let (food, mine) = f
        .store
        .run(move |state| {
            let event = state.politics.events.iter().find(|e| e.id.0 == id).unwrap();
            (
                state.character.food,
                event.contributed_by(state.character.id),
            )
        })
        .await
        .unwrap();
    assert_eq!((food, mine), (70, 30));
}

#[tokio::test]
async fn the_same_idempotency_key_counts_once() {
    let (f, id) = opened("gray_gorge", "orc_food_shortage").await;
    let before = progress(&f, &id).await;
    let v = version(&f).await;
    let request = contribute(&id, None, Some(20), v, "same");
    f.act(request.clone()).await.unwrap();
    let after_first = version(&f).await;
    f.act(request).await.unwrap();
    assert_eq!(progress(&f, &id).await, before + 20);
    assert_eq!(version(&f).await, after_first);
    let food = f.store.run(|s| s.character.food).await.unwrap();
    assert_eq!(food, 80);
}

#[tokio::test]
async fn a_closed_event_unknown_event_and_wrong_place_are_rejected() {
    let (f, id) = opened("gray_gorge", "orc_food_shortage").await;
    let v = version(&f).await;
    assert_eq!(
        rejection(&f, contribute("evt_999", None, None, v, "a")).await,
        ErrorCode::TargetNotFound
    );
    let closing = id.clone();
    f.store
        .run(move |state| {
            let event = state
                .politics
                .events
                .iter_mut()
                .find(|e| e.id.0 == closing)
                .unwrap();
            event.state = EventState::Expired;
        })
        .await
        .unwrap();
    assert_eq!(
        rejection(&f, contribute(&id, None, None, v, "b")).await,
        ErrorCode::EventNotActive
    );

    let (f, id) = opened("gate", "orc_food_shortage").await;
    let v = version(&f).await;
    assert_eq!(
        rejection(&f, contribute(&id, None, None, v, "c")).await,
        ErrorCode::InvalidAction
    );
}

#[tokio::test]
async fn not_enough_food_and_too_much_are_rejected_without_changes() {
    let (f, id) = opened("gray_gorge", "orc_food_shortage").await;
    let v = version(&f).await;
    let before = progress(&f, &id).await;
    assert_eq!(
        rejection(&f, contribute(&id, None, Some(101), v, "x")).await,
        ErrorCode::InvalidAction
    );
    f.store.run(|s| s.character.food = 5).await.unwrap();
    assert_eq!(
        rejection(&f, contribute(&id, None, Some(10), v, "y")).await,
        ErrorCode::InvalidAction
    );
    assert_eq!(progress(&f, &id).await, before);
    assert_eq!(f.store.run(|s| s.character.food).await.unwrap(), 5);
    assert_eq!(version(&f).await, v);
}

#[tokio::test]
async fn scouting_counts_once_per_event() {
    let (f, id) = opened("gray_gorge", "orc_food_shortage").await;
    let before = progress(&f, &id).await;
    let v = version(&f).await;
    let scout = Some(ContributionKind::Scout);
    f.act(contribute(&id, scout, None, v, "sc1")).await.unwrap();
    assert_eq!(progress(&f, &id).await, before + 20);
    let v = version(&f).await;
    assert_eq!(
        rejection(&f, contribute(&id, scout, None, v, "sc2")).await,
        ErrorCode::InvalidAction
    );
}

#[tokio::test]
async fn contribute_event_is_offered_only_in_the_event_region() {
    let (f, _) = opened("gray_gorge", "orc_food_shortage").await;
    let at_gorge = f
        .store
        .run(|s| view::available_ids(s, GameTime(START + 21_600)))
        .await
        .unwrap();
    assert!(at_gorge.contains(&ActionId::ContributeEvent));
    f.store
        .run(|s| {
            s.character.position = Position::AtNode {
                location: LocationId::new("gate"),
            }
        })
        .await
        .unwrap();
    let at_gate = f
        .store
        .run(|s| view::available_ids(s, GameTime(START + 21_600)))
        .await
        .unwrap();
    assert!(!at_gate.contains(&ActionId::ContributeEvent));
}

#[tokio::test]
async fn enough_supply_resolves_the_event_and_stops_the_chain() {
    let (f, id) = opened("gray_gorge", "orc_food_shortage").await;
    f.store.run(|s| s.character.food = 1_000).await.unwrap();
    for n in 0..4 {
        let v = version(&f).await;
        let result = f
            .act(contribute(
                &id,
                Some(ContributionKind::Supply),
                Some(100),
                v,
                &format!("k{n}"),
            ))
            .await;
        if result.is_err() {
            break;
        }
    }
    let (state, outcome, followups) = f
        .store
        .run(move |s| {
            let event = s.politics.events.iter().find(|e| e.id.0 == id).unwrap();
            let followups = s
                .politics
                .events
                .iter()
                .filter(|e| e.template.0 == "orc_scout_party")
                .count();
            (event.state, event.outcome, followups)
        })
        .await
        .unwrap();
    assert_eq!(state, EventState::Resolved);
    assert_eq!(outcome, Some(EventOutcome::Success));
    assert_eq!(followups, 0);
}
