//! 이동 중 10분 조우 판정: 판정 횟수·정지 위치·취소·결정성을 수동 시계로 확인한다.
//! 시계 배율 6 이라 실제 100초 = 게임 10분이다.

use living_world_domain::ids::{LocationId, RouteId};
use living_world_domain::time::Position;
use living_world_protocol::{ActionId, EventBody, StateVersion};

use super::fixture::{Fixture, fixture, go, request};
use crate::world::usecase::snapshot;

const TEN_MINUTES: u64 = 100;

/// 이동 작업 수 (월드와 함께 도는 주변 갱신 작업 하나는 뺀다).
/// 이동 작업 수 (월드와 함께 도는 주변 갱신 작업 하나는 뺀다).
async fn jobs(f: &Fixture) -> usize {
    f.store.run(|state| state.jobs.len() - 4).await.unwrap()
}

#[tokio::test]
async fn start_schedules_arrival_and_first_check() {
    let f = fixture();
    f.act(go("north_forest", 1, "a")).await.unwrap();
    assert_eq!(jobs(&f).await, 2);
}

#[tokio::test]
async fn short_move_schedules_only_the_arrival_job() {
    let f = fixture();
    f.set_route(2, 8).await;
    f.act(go("north_forest", 1, "a")).await.unwrap();
    assert_eq!(jobs(&f).await, 1);
}

#[tokio::test]
async fn certain_encounter_stops_on_route_at_the_first_checkpoint() {
    let f = fixture();
    f.set_route(10, 30).await;
    f.act(go("north_forest", 1, "a")).await.unwrap();
    f.time.advance_seconds(TEN_MINUTES);
    f.settle().await;
    assert_eq!(
        f.position().await,
        Position::StoppedOnRoute {
            route: RouteId::new("gate_north_forest"),
            from: LocationId::new("gate"),
            to: LocationId::new("north_forest"),
            traveled_seconds: 600,
        }
    );
    assert_eq!(f.kinds().await, ["started", "encounter"]);
    assert_eq!(f.version().await, StateVersion(3));
    assert_eq!(jobs(&f).await, 0);
}

#[tokio::test]
async fn late_settle_still_stops_at_the_checkpoint_not_at_now() {
    let f = fixture();
    f.set_route(10, 30).await;
    f.act(go("north_forest", 1, "a")).await.unwrap();
    f.time.advance_seconds(TEN_MINUTES * 2 + 50);
    f.settle().await;
    assert!(matches!(
        f.position().await,
        Position::StoppedOnRoute {
            traveled_seconds: 600,
            ..
        }
    ));
    f.settle().await;
    assert_eq!(f.version().await, StateVersion(3));
}

#[tokio::test]
async fn snapshot_shows_stopped_position_without_movement() {
    let f = fixture();
    f.set_route(10, 30).await;
    f.act(go("north_forest", 1, "a")).await.unwrap();
    f.time.advance_seconds(TEN_MINUTES + 30);
    let snap = snapshot(&f.store, f.clock.clone(), Default::default())
        .await
        .unwrap();
    assert!(snap.movement.is_none());
    assert!(matches!(
        snap.character.position,
        Position::StoppedOnRoute { .. }
    ));
    assert!(snap.encounter.is_some());
}

#[tokio::test]
async fn encounter_event_carries_the_stopped_position() {
    let f = fixture();
    f.set_route(10, 30).await;
    f.act(go("north_forest", 1, "a")).await.unwrap();
    f.time.advance_seconds(TEN_MINUTES);
    f.settle().await;
    let events = f
        .store
        .run(|state| state.events.since(living_world_protocol::EventSeq(0)))
        .await
        .unwrap();
    let Some(EventBody::EncounterStarted { position, .. }) = events.last().map(|e| e.body.clone())
    else {
        panic!("마지막 이벤트는 조우여야 한다");
    };
    assert!(matches!(
        position,
        Some(Position::StoppedOnRoute {
            traveled_seconds: 600,
            ..
        })
    ));
}

#[tokio::test]
async fn safe_route_arrives_without_encounter_and_checks_each_interval() {
    let f = fixture();
    f.set_route(0, 30).await;
    f.act(go("north_forest", 1, "a")).await.unwrap();
    f.time.advance_seconds(TEN_MINUTES);
    f.settle().await;
    assert_eq!(jobs(&f).await, 2); // 다음 판정(20분)과 도착
    f.time.advance_seconds(TEN_MINUTES);
    f.settle().await;
    assert_eq!(jobs(&f).await, 1); // 도착만 남는다 (마지막 판정은 도착 작업이 한다)
    f.time.advance_seconds(TEN_MINUTES);
    f.settle().await;
    assert_eq!(f.kinds().await, ["started", "completed"]);
}

#[tokio::test]
async fn partial_last_piece_can_encounter_at_arrival_with_proportional_chance() {
    let f = fixture();
    f.set_route(10, 5).await; // 5분: 위험도 10 → 100% × 5/10 = 50%
    f.act(go("north_forest", 1, "a")).await.unwrap();
    f.time.advance_seconds(TEN_MINUTES);
    f.settle().await;
    let kinds = f.kinds().await;
    // 시드가 고정이라 결과는 재현된다: 도착하거나, 도착한 곳에서 조우한다.
    assert_eq!(kinds[..2], ["started", "completed"]);
    assert!(matches!(f.position().await, Position::AtNode { .. }));
}

#[tokio::test]
async fn cancel_removes_pending_checks_and_nothing_rolls_afterwards() {
    let f = fixture();
    f.set_route(10, 30).await;
    f.act(go("north_forest", 1, "a")).await.unwrap();
    f.time.advance_seconds(TEN_MINUTES / 2);
    f.act(request(ActionId::CancelMove, None, 2, "b"))
        .await
        .unwrap();
    assert_eq!(jobs(&f).await, 0);
    f.time.advance_seconds(TEN_MINUTES * 10);
    f.settle().await;
    assert_eq!(f.kinds().await, ["started", "cancelled"]);
}

#[tokio::test]
async fn move_does_not_resume_after_an_encounter_and_can_be_restarted() {
    let f = fixture();
    f.set_route(10, 30).await;
    f.act(go("north_forest", 1, "a")).await.unwrap();
    f.time.advance_seconds(TEN_MINUTES * 5);
    f.settle().await;
    assert_eq!(f.kinds().await, ["started", "encounter"]);
    assert!(matches!(
        f.position().await,
        Position::StoppedOnRoute { .. }
    ));
    // 플레이어가 다시 지시하면 멈춘 지점이 출발점이고 조우는 지워진다.
    f.set_route(0, 30).await;
    f.act(go("north_forest", 3, "c")).await.unwrap();
    assert!(matches!(f.position().await, Position::OnRoute { .. }));
    let snap = snapshot(&f.store, f.clock.clone(), Default::default())
        .await
        .unwrap();
    assert!(snap.encounter.is_none());
}

#[tokio::test]
async fn same_world_and_seed_give_the_same_outcome() {
    async fn run() -> (Vec<&'static str>, Position) {
        let f = fixture();
        f.set_route(5, 60).await;
        f.act(go("north_forest", 1, "a")).await.unwrap();
        f.time.advance_seconds(TEN_MINUTES * 7);
        f.settle().await;
        (f.kinds().await, f.position().await)
    }
    assert_eq!(run().await, run().await);
}

#[tokio::test]
async fn cooldown_skips_checks_until_it_ends_then_the_encounter_comes() {
    let f = fixture();
    f.set_route(10, 30).await;
    f.act(go("north_forest", 1, "a")).await.unwrap();
    // 출발 15분 뒤까지 쿨다운: 10분 판정은 건너뛰고 20분 판정에서 조우한다.
    f.store
        .run(|state| {
            let departed = state.travel.as_ref().unwrap().departed_at;
            state.encounter_cooldown_until = Some(departed.plus_minutes(15));
        })
        .await
        .unwrap();
    f.time.advance_seconds(TEN_MINUTES);
    f.settle().await;
    assert_eq!(f.kinds().await, ["started"]);
    f.time.advance_seconds(TEN_MINUTES);
    f.settle().await;
    assert_eq!(f.kinds().await, ["started", "encounter"]);
    let stopped = f.position().await;
    assert!(
        matches!(
            stopped,
            Position::StoppedOnRoute {
                traveled_seconds: 1_200,
                ..
            }
        ),
        "{stopped:?}"
    );
}

#[tokio::test]
async fn an_immediate_restart_after_a_battle_skips_only_the_first_roll() {
    use living_world_rules::movement::cooldown_until;

    let f = fixture();
    f.set_route(10, 30).await;
    f.act(go("north_forest", 1, "a")).await.unwrap();
    // 쿨다운 20분(D-015)이 출발 시각에 막 시작: +10분 판정만 건너뛰고 +20분 판정부터 굴린다.
    f.store
        .run(|state| {
            let departed = state.travel.as_ref().unwrap().departed_at;
            state.encounter_cooldown_until = Some(cooldown_until(departed));
        })
        .await
        .unwrap();
    f.time.advance_seconds(TEN_MINUTES);
    f.settle().await;
    assert_eq!(f.kinds().await, ["started"]);
    f.time.advance_seconds(TEN_MINUTES);
    f.settle().await;
    assert_eq!(f.kinds().await, ["started", "encounter"]);
}

#[tokio::test]
async fn a_finished_battle_starts_the_cooldown_at_the_paused_game_time() {
    use living_world_domain::time::GameTime;
    use living_world_protocol::{BattleEndInfo, BattleId, BattleResult};

    use crate::world::finish_battle;

    let f = fixture();
    let end = BattleEndInfo {
        battle_id: BattleId(1),
        tick: 10,
        result: BattleResult::Draw,
        tamed: Vec::new(),
        unit_records: Vec::new(),
        place: None,
        replay_available: false,
        party: None,
    };
    finish_battle(&f.store, f.clock.clone(), end, |_| {})
        .await
        .unwrap();
    let until = f
        .store
        .run(|state| state.encounter_cooldown_until)
        .await
        .unwrap();
    assert_eq!(until, Some(GameTime(super::fixture::START + 20 * 60)));
}
