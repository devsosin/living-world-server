//! 스탯 배분 `allocate_stat`·스냅샷 구성·레벨업 포인트 (design/33, SRV-185).

use living_world_domain::stats::StatId;
use living_world_protocol::{ActionId, ErrorCode, EventBody, EventSeq};

use super::fixture::{fixture, request};
use super::monsters::with_wolf;
use super::outcome::fight;
use crate::world::errors::WorldError;
use crate::world::usecase::outcome::apply;
use crate::world::usecase::snapshot;

fn allocate(
    stat: &str,
    amount: Option<u32>,
    version: u64,
    key: &str,
) -> living_world_protocol::ActionRequest {
    let mut req = request(ActionId::AllocateStat, Some(stat), version, key);
    req.amount = amount;
    req
}

async fn give_points(f: &super::fixture::Fixture, points: u32) {
    f.store
        .run(move |state| state.character.unspent_points = points)
        .await
        .unwrap();
}

fn code(result: Result<(), WorldError>) -> ErrorCode {
    match result {
        Err(WorldError::Rejected(error)) => error.code,
        other => panic!("거절이어야 한다: {other:?}"),
    }
}

#[tokio::test]
async fn allocating_spends_points_updates_the_snapshot_and_emits_one_event() {
    let f = fixture();
    give_points(&f, 5).await;
    let before = snapshot(&f.store, f.clock.clone(), Default::default())
        .await
        .unwrap()
        .character;
    assert_eq!(before.unspent_points, 5);
    let version = f.version().await.0;
    f.act(allocate("str", None, version, "a1")).await.unwrap();
    let after = snapshot(&f.store, f.clock.clone(), Default::default())
        .await
        .unwrap()
        .character;
    assert_eq!(after.unspent_points, 4);
    let str_before = before
        .base_stats
        .iter()
        .find(|s| s.id == StatId::Str)
        .unwrap();
    let str_after = after
        .base_stats
        .iter()
        .find(|s| s.id == StatId::Str)
        .unwrap();
    assert_eq!(str_after.allocated, str_before.allocated + 1);
    assert_eq!(str_after.total, str_before.total + 1);
    assert!(after.effective_stats.unwrap().attack > before.effective_stats.unwrap().attack);
    let events = f.store.run(|s| s.events.since(EventSeq(0))).await.unwrap();
    let allocated: Vec<_> = events
        .iter()
        .filter_map(|e| match &e.body {
            EventBody::StatAllocated {
                stat,
                unspent_points,
                changes,
            } => Some((*stat, *unspent_points, changes.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(allocated.len(), 1);
    let (stat, left, changes) = &allocated[0];
    assert_eq!((*stat, *left), (StatId::Str, 4));
    assert!(!changes.is_empty() && changes.iter().all(|c| c.after > c.before));
}

#[tokio::test]
async fn an_explicit_amount_of_one_works_and_any_other_amount_is_refused() {
    let f = fixture();
    give_points(&f, 2).await;
    let version = f.version().await.0;
    f.act(allocate("vit", Some(1), version, "a1"))
        .await
        .unwrap();
    let version = f.version().await.0;
    assert_eq!(
        code(f.act(allocate("vit", Some(3), version, "a2")).await),
        ErrorCode::InvalidAction
    );
    let left = f.store.run(|s| s.character.unspent_points).await.unwrap();
    assert_eq!(left, 1);
}

#[tokio::test]
async fn without_enough_points_nothing_changes() {
    let f = fixture();
    give_points(&f, 0).await;
    let version = f.version().await.0;
    let before = f.store.run(|s| s.character.clone()).await.unwrap();
    assert_eq!(
        code(f.act(allocate("agi", None, version, "a1")).await),
        ErrorCode::NoUnspentPoints
    );
    assert_eq!(
        code(f.act(allocate("sense", Some(1), version, "a3")).await),
        ErrorCode::TargetNotFound
    );
    let after = f.store.run(|s| s.character.clone()).await.unwrap();
    assert_eq!(before, after);
    assert_eq!(f.version().await.0, version);
}

#[tokio::test]
async fn allocating_is_refused_during_a_fight() {
    let f = fixture();
    give_points(&f, 2).await;
    f.store.run(|s| s.engaging = true).await.unwrap();
    let version = f.version().await.0;
    assert_eq!(
        code(f.act(allocate("str", Some(1), version, "a1")).await),
        ErrorCode::InBattle
    );
    let left = f.store.run(|s| s.character.unspent_points).await.unwrap();
    assert_eq!(left, 2);
}

#[tokio::test]
async fn the_same_request_twice_spends_the_points_once() {
    let f = fixture();
    give_points(&f, 1).await;
    let version = f.version().await.0;
    f.act(allocate("int", Some(1), version, "same"))
        .await
        .unwrap();
    // 같은 키·같은 요청: 첫 응답을 그대로 돌려주고 포인트를 다시 쓰지 않는다.
    f.act(allocate("int", Some(1), version, "same"))
        .await
        .unwrap();
    let (left, spent) = f
        .store
        .run(|s| (s.character.unspent_points, s.character.allocated.intellect))
        .await
        .unwrap();
    assert_eq!((left, spent), (0, 1));
    // 다른 키로 같은 일을 또 하면 잔여 검사가 막는다.
    let version = f.version().await.0;
    assert_eq!(
        code(f.act(allocate("int", Some(1), version, "other")).await),
        ErrorCode::NoUnspentPoints
    );
}

#[tokio::test]
async fn the_action_is_offered_only_with_unspent_points() {
    let f = fixture();
    let none = snapshot(&f.store, f.clock.clone(), Default::default())
        .await
        .unwrap();
    assert!(!none.available_actions.contains(&ActionId::AllocateStat));
    give_points(&f, 1).await;
    let some = snapshot(&f.store, f.clock.clone(), Default::default())
        .await
        .unwrap();
    assert!(some.available_actions.contains(&ActionId::AllocateStat));
}

#[tokio::test]
async fn a_level_up_victory_grants_one_point_per_level_and_says_so() {
    let mut state = with_wolf(1460);
    let before = state.character.unspent_points;
    let report = fight(&mut state, &[]);
    apply(&mut state, &report);
    let gained = state.character.level - 1;
    assert!(gained >= 1);
    assert_eq!(state.character.unspent_points, before + gained);
    let events = state.events.since(EventSeq(0));
    let points: Vec<_> = events
        .iter()
        .filter_map(|e| match e.body {
            EventBody::StatPointsGained {
                points,
                unspent_points,
            } => Some((points, unspent_points)),
            _ => None,
        })
        .collect();
    assert_eq!(points, [(gained, state.character.unspent_points)]);
}

#[tokio::test]
async fn the_allocation_preview_matches_the_real_allocation_and_changes_nothing() {
    use crate::world::usecase::allocation_preview;
    let f = fixture();
    give_points(&f, 4).await;
    for (index, name) in ["str", "vit", "agi", "int"].into_iter().enumerate() {
        let version = f.version().await;
        let preview = allocation_preview(&f.store).await.unwrap();
        assert_eq!(f.version().await, version, "조회는 상태를 바꾸지 않는다");
        assert_eq!(preview.state_version, version);
        assert_eq!(preview.stats.len(), 4);
        assert!(preview.stats.iter().all(|s| s.attributes.len() == 9));
        let predicted: Vec<_> = preview
            .stats
            .iter()
            .find(|s| serde_json::to_value(s.stat).unwrap() == name)
            .unwrap()
            .attributes
            .iter()
            .filter(|c| c.before != c.after)
            .cloned()
            .collect();
        f.act(allocate(name, None, version.0, name)).await.unwrap();
        let events = f.store.run(|s| s.events.since(EventSeq(0))).await.unwrap();
        let changes = events
            .iter()
            .rev()
            .find_map(|e| match &e.body {
                EventBody::StatAllocated { changes, .. } => Some(changes.clone()),
                _ => None,
            })
            .unwrap();
        assert_eq!(predicted, changes, "{name}");
        assert_eq!(preview.unspent_points, 4 - index as u32);
    }
}

#[test]
fn stat_gain_text_is_the_result_sentence_with_a_real_josa() {
    for (stat, text) in [
        (StatId::Str, "힘이 1 올랐습니다."),
        (StatId::Vit, "체력이 1 올랐습니다."),
        (StatId::Agi, "민첩이 1 올랐습니다."),
        (StatId::Int, "지능이 1 올랐습니다."),
    ] {
        assert_eq!(super::super::stats::stat_gain_text(stat), text);
    }
}
