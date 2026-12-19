//! 전투 뒤 이동 계속 시험 (SRV-62): 승리+HP 충분 → 자동 재개, 패배·도주·무승부·HP 30% 미만 → 멈춤+선택지,
//! 옵션 끔 → 예전처럼 멈춤, 요청에서 필드를 생략하면 켬. 전투는 `conclude` 로 끝낸다.

use living_world_domain::time::{GameTime, Position};
use living_world_protocol::{
    ActionId, BattleEndInfo, BattleId, BattleResult, EventBody, EventSeq, PauseReason,
};

use super::fixture::{Fixture, START, fixture, go, request};
use crate::clock::Clock;
use crate::world::usecase::battle::conclude;
use crate::world::usecase::snapshot;

const TEN_MINUTES: u64 = 100;

fn victory() -> BattleResult {
    BattleResult::Victory {
        experience: 0,
        boss_experience: 0,
        gold: 0,
        drops: Vec::new(),
    }
}

fn defeat() -> BattleResult {
    BattleResult::Defeat {
        hp_recovery_ratio: 0.3,
        experience_loss_ratio: 0.0,
        injured_units: Vec::new(),
    }
}

/// 확정 조우 경로(30 분)로 출발해 첫 판정(10 게임분)에서 조우로 멈춘다. `flag` 는 `continue_after_battle`.
async fn stopped_by_encounter(flag: Option<bool>) -> Fixture {
    let f = fixture();
    f.set_route(10, 30).await;
    let mut req = go("north_forest", 1, "a");
    req.continue_after_battle = flag;
    f.act(req).await.unwrap();
    f.time.advance_seconds(TEN_MINUTES);
    f.settle().await;
    assert!(matches!(
        f.position().await,
        Position::StoppedOnRoute { .. }
    ));
    f
}

/// 전투가 `result` 로 끝나고 HP 가 `hp` 가 된 채 월드가 정리된다 (클록은 멈춘 시각 그대로).
async fn end_battle(f: &Fixture, result: BattleResult, hp: u32) {
    let now = f.clock.now().game_time;
    f.store
        .run(move |state| {
            state.encounter_cooldown_until = None;
            let end = BattleEndInfo {
                battle_id: BattleId(1),
                tick: 10,
                result,
                tamed: Vec::new(),
                unit_records: Vec::new(),
                place: None,
                replay_available: false,
                party: None,
            };
            conclude(state, now, end, move |state| state.character.hp = hp);
        })
        .await
        .unwrap();
}

async fn bodies(f: &Fixture) -> Vec<EventBody> {
    f.store
        .run(|state| state.events.since(EventSeq(0)))
        .await
        .unwrap()
        .into_iter()
        .map(|event| event.body)
        .collect()
}

async fn snap(f: &Fixture) -> living_world_protocol::Snapshot {
    snapshot(&f.store, f.clock.clone(), Default::default())
        .await
        .unwrap()
}

#[tokio::test]
async fn a_victory_with_enough_hp_resumes_the_same_move_automatically() {
    let f = stopped_by_encounter(None).await;
    end_battle(&f, victory(), 80).await;
    let snap = snap(&f).await;
    let movement = snap.movement.expect("이동이 다시 시작됐다");
    assert_eq!(movement.to.unwrap().0, "north_forest");
    assert!(snap.paused_move.is_none());
    let events = bodies(&f).await;
    assert!(matches!(
        events.last(),
        Some(EventBody::MoveStarted { resumed: true, .. })
    ));
    assert!(
        events
            .iter()
            .any(|body| matches!(body, EventBody::BattleEnded(_)))
    );
}

#[tokio::test]
async fn the_resumed_move_can_arrive_and_clears_the_resume_state() {
    let f = stopped_by_encounter(None).await;
    f.set_encounter(false).await;
    end_battle(&f, victory(), 80).await;
    f.time.advance_seconds(3600);
    f.settle().await;
    assert!(matches!(f.position().await, Position::AtNode { .. }));
    let kept = f.store.run(|state| state.resume.is_some()).await.unwrap();
    assert!(!kept, "도착하면 이어 갈 이동은 지워진다");
}

#[tokio::test]
async fn low_hp_after_a_victory_pauses_with_choices() {
    let f = stopped_by_encounter(None).await;
    end_battle(&f, victory(), 29).await;
    let snap = snap(&f).await;
    assert!(snap.movement.is_none());
    let paused = snap.paused_move.expect("멈춤 선택지");
    assert_eq!(paused.reason, PauseReason::LowHp);
    assert_eq!(paused.destination.unwrap().0, "north_forest");
    assert!(snap.available_actions.contains(&ActionId::ResumeMove));
    assert!(snap.available_actions.contains(&ActionId::Rest));
    let texts = f
        .store
        .run(|state| state.events.since(EventSeq(0)))
        .await
        .unwrap();
    assert!(
        texts.last().unwrap().text.is_empty(),
        "멈춤은 로그 줄을 남기지 않는다"
    );
    assert!(matches!(
        bodies(&f).await.last(),
        Some(EventBody::MovePaused {
            reason: PauseReason::LowHp,
            ..
        })
    ));
}

#[tokio::test]
async fn defeat_flee_and_draw_pause_even_with_full_hp() {
    for (result, reason) in [
        (defeat(), PauseReason::Defeat),
        (BattleResult::Fled, PauseReason::Fled),
        (BattleResult::Draw, PauseReason::Draw),
    ] {
        let f = stopped_by_encounter(None).await;
        end_battle(&f, result, 100).await;
        assert_eq!(snap(&f).await.paused_move.unwrap().reason, reason);
    }
}

#[tokio::test]
async fn resume_move_continues_a_paused_move_and_rejects_without_one() {
    let f = stopped_by_encounter(None).await;
    let version = f.version().await.0;
    let nothing = f
        .act(request(ActionId::ResumeMove, None, version, "early"))
        .await;
    assert!(nothing.is_err(), "멈춘 이동이 없다");
    end_battle(&f, BattleResult::Fled, 100).await;
    f.set_encounter(false).await;
    let version = f.version().await.0;
    f.act(request(ActionId::ResumeMove, None, version, "go"))
        .await
        .unwrap();
    let snap = snap(&f).await;
    assert!(snap.movement.is_some());
    assert!(snap.paused_move.is_none());
}

#[tokio::test]
async fn turning_the_option_off_keeps_the_old_behaviour_of_stopping_silently() {
    let f = stopped_by_encounter(Some(false)).await;
    end_battle(&f, victory(), 100).await;
    let snap = snap(&f).await;
    assert!(snap.movement.is_none());
    assert!(snap.paused_move.is_none());
    assert!(
        !bodies(&f)
            .await
            .iter()
            .any(|body| matches!(body, EventBody::MovePaused { .. }))
    );
}

#[tokio::test]
async fn a_defeat_pause_can_still_continue_from_the_home_gate() {
    let f = stopped_by_encounter(None).await;
    end_battle(&f, defeat(), 30).await;
    f.store
        .run(|state| {
            state.character.position = Position::AtNode {
                location: state.home.clone(),
            }
        })
        .await
        .unwrap();
    f.set_encounter(false).await;
    let version = f.version().await.0;
    f.act(request(ActionId::ResumeMove, None, version, "go"))
        .await
        .unwrap();
    assert!(snap(&f).await.movement.is_some());
    assert!(f.clock.now().game_time >= GameTime(START));
}
