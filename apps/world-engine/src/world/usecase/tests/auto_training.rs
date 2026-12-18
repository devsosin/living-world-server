//! 자동 수련 시험 (design/34 C, D-145·D-149): 서버가 허수아비를 대신 치고, 요약 이벤트만 남기고, 규칙대로 멈춘다.

use living_world_domain::character::{PROGRESS_SCALE, Stamina};
use living_world_domain::ids::LocationId;
use living_world_domain::stats::StatId;
use living_world_domain::time::{GameTime, Position};
use living_world_protocol::{ActionId, ErrorCode, EventBody, EventSeq, TrainingStopReason};

use super::fixture::{Fixture, fixture, go, request};
use crate::clock::Clock;
use crate::world::errors::WorldError;
use crate::world::repository::ClientSignal;
use crate::world::usecase::snapshot;

async fn send(f: &Fixture, action: ActionId, key: &str) -> Result<(), WorldError> {
    f.settle().await;
    let version = f.version().await.0;
    f.act(request(action, None, version, key)).await
}

async fn refill(f: &Fixture, level: u32, stamina: u32) {
    f.store
        .run(move |state| {
            state.character.level = level;
            state.character.stamina = Some(Stamina {
                current: stamina,
                max: 100,
            });
        })
        .await
        .unwrap();
}

async fn hits(f: &Fixture) -> Option<u32> {
    f.store
        .run(|s| s.auto_training.as_ref().map(|auto| auto.hits))
        .await
        .unwrap()
}

async fn summaries(f: &Fixture) -> Vec<Option<TrainingStopReason>> {
    f.store
        .run(|s| s.events.since(EventSeq(0)))
        .await
        .unwrap()
        .iter()
        .filter_map(|event| match &event.body {
            EventBody::TrainingProgress { stopped, .. } => Some(*stopped),
            _ => None,
        })
        .collect()
}

async fn rejected(result: Result<(), WorldError>) -> ErrorCode {
    let Err(WorldError::Rejected(error)) = result else {
        panic!("거절돼야 한다: {result:?}")
    };
    error.code
}

#[tokio::test]
async fn the_server_strikes_on_its_own_and_reports_in_summaries_not_per_hit() {
    let f = fixture();
    f.set_encounter(false).await;
    refill(&f, 70, 100).await;
    send(&f, ActionId::StartTraining, "s").await.unwrap();
    // 6배속: 타격 간격은 게임 6초 = 실제 1초. 20초 동안 스스로 20타 안팎을 친다.
    for _ in 0..20 {
        f.time.advance_seconds(1);
        f.settle().await;
    }
    let count = hits(&f).await.unwrap();
    assert!((19..=21).contains(&count), "{count}");
    // 스탯이 오르지 않는 동안에는 요약이 시작 때 한 번뿐이고 타격마다 이벤트는 없다 (D-168 B).
    let list = summaries(&f).await;
    assert_eq!(list, [None], "{list:?}");
    let total = f
        .store
        .run(|s| s.events.since(EventSeq(0)).len())
        .await
        .unwrap();
    assert!(total < 4, "{total}");
    // 스냅샷은 세션을 보이고 켜 있는 동안 직접 치기는 거절한다.
    let snap = snapshot(&f.store, f.clock.clone(), Default::default())
        .await
        .unwrap();
    assert!(snap.character.auto_training.is_some());
    assert!(
        !serde_json::to_string(&snap.character)
            .unwrap()
            .contains("hits")
    );
    assert!(snap.available_actions.contains(&ActionId::StopTraining));
    assert!(!snap.available_actions.contains(&ActionId::StartTraining));
    let code = rejected(send(&f, ActionId::TrainDummy, "d").await).await;
    assert_eq!(code, ErrorCode::InvalidAction);
}

#[tokio::test]
async fn start_and_stop_are_idempotent_and_stop_reports_why() {
    let f = fixture();
    f.set_encounter(false).await;
    refill(&f, 70, 100).await;
    send(&f, ActionId::StartTraining, "a").await.unwrap();
    send(&f, ActionId::StartTraining, "b").await.unwrap();
    assert_eq!(summaries(&f).await.len(), 1, "두 번째 켜기는 변화가 없다");
    for _ in 0..5 {
        f.time.advance_seconds(1);
        f.settle().await;
    }
    send(&f, ActionId::StopTraining, "c").await.unwrap();
    send(&f, ActionId::StopTraining, "d").await.unwrap();
    assert_eq!(hits(&f).await, None);
    let list = summaries(&f).await;
    assert_eq!(*list.last().unwrap(), Some(TrainingStopReason::Manual));
    assert_eq!(list.iter().filter(|s| s.is_some()).count(), 1);
}

#[tokio::test]
async fn it_stops_when_stamina_runs_out() {
    let f = fixture();
    f.set_encounter(false).await;
    refill(&f, 70, 100).await;
    send(&f, ActionId::StartTraining, "a").await.unwrap();
    f.time.advance_seconds(3);
    f.settle().await;
    // 6배속에서는 쉬는 회복이 타격 비용을 거의 메우므로, 스태미나를 바닥으로 만들고 회복 기준 시각을 미래로 밀어 둔다.
    let now = f.clock.now().game_time;
    f.store
        .run(move |s| {
            s.character.stamina = Some(Stamina {
                current: 0,
                max: 100,
            });
            s.stamina_mark = GameTime(now.0 + 100_000);
        })
        .await
        .unwrap();
    for _ in 0..10 {
        f.time.advance_seconds(1);
        f.settle().await;
    }
    assert_eq!(hits(&f).await, None);
    let stopped = *summaries(&f).await.last().unwrap();
    assert_eq!(stopped, Some(TrainingStopReason::StaminaEmpty));
    // 스태미나가 없으면 켜지도 못한다.
    let code = rejected(send(&f, ActionId::StartTraining, "b").await).await;
    assert_eq!(code, ErrorCode::InvalidAction);
}

#[tokio::test]
async fn it_stops_when_the_client_has_been_silent_for_30_seconds() {
    let f = fixture();
    f.set_encounter(false).await;
    refill(&f, 70, 100).await;
    let clock = f.clock.clone();
    f.store
        .run(move |s| {
            s.signal = ClientSignal::tracked(clock);
            s.signal.touch();
        })
        .await
        .unwrap();
    send(&f, ActionId::StartTraining, "a").await.unwrap();
    for _ in 0..20 {
        f.time.advance_seconds(1);
        f.settle().await;
    }
    assert!(hits(&f).await.is_some(), "30초 안에는 계속한다");
    for _ in 0..15 {
        f.time.advance_seconds(1);
        f.settle().await;
    }
    assert_eq!(hits(&f).await, None);
    let stopped = *summaries(&f).await.last().unwrap();
    assert_eq!(stopped, Some(TrainingStopReason::Disconnected));
}

#[tokio::test]
async fn starting_a_trip_stops_it_at_once() {
    let f = fixture();
    f.set_encounter(false).await;
    refill(&f, 70, 100).await;
    send(&f, ActionId::StartTraining, "a").await.unwrap();
    let version = f.version().await.0;
    f.act(go("north_forest", version, "m")).await.unwrap();
    assert_eq!(hits(&f).await, None);
    let stopped = *summaries(&f).await.last().unwrap();
    assert_eq!(stopped, Some(TrainingStopReason::Moving));
    // 이동 중에는 켤 수 없다.
    let code = rejected(send(&f, ActionId::StartTraining, "b").await).await;
    assert_eq!(code, ErrorCode::InvalidAction);
}

#[tokio::test]
async fn it_stops_at_the_level_cap_and_does_not_start_when_the_day_is_spent() {
    let f = fixture();
    f.set_encounter(false).await;
    // 레벨 1 의 상한은 +1 이다: 힘이 이미 1 이면 켤 수 없다. 숨은 점수가 오르는 단계 장소(정문)가 아닌 정착지에서다.
    f.store
        .run(|s| {
            s.character.position = Position::AtNode {
                location: LocationId::new("arden_farm"),
            };
            s.character.trained = s.character.trained.with_added(StatId::Str, 1);
            s.character.stamina = Some(Stamina {
                current: 100,
                max: 100,
            });
        })
        .await
        .unwrap();
    let code = rejected(send(&f, ActionId::StartTraining, "a").await).await;
    assert_eq!(code, ErrorCode::InvalidAction);
}

#[tokio::test]
async fn auto_training_texts_carry_no_numbers() {
    let f = fixture();
    f.set_encounter(false).await;
    refill(&f, 70, 100).await;
    send(&f, ActionId::StartTraining, "a").await.unwrap();
    for _ in 0..12 {
        f.time.advance_seconds(1);
        f.settle().await;
    }
    send(&f, ActionId::StopTraining, "b").await.unwrap();
    let texts: Vec<String> = f
        .store
        .run(|s| {
            s.events
                .since(EventSeq(0))
                .iter()
                .filter(|e| matches!(e.body, EventBody::TrainingProgress { .. }))
                .map(|e| e.text.clone())
                .collect()
        })
        .await
        .unwrap();
    assert!(texts.len() >= 2, "{texts:?}");
    assert!(
        texts.iter().all(|t| !t.chars().any(|c| c.is_ascii_digit())),
        "{texts:?}"
    );
}

async fn gained_counts(f: &Fixture) -> Vec<(usize, Option<TrainingStopReason>)> {
    f.store
        .run(|s| {
            s.events
                .since(EventSeq(0))
                .iter()
                .filter_map(|e| match &e.body {
                    EventBody::TrainingProgress {
                        gained, stopped, ..
                    } => Some((gained.len(), *stopped)),
                    _ => None,
                })
                .collect()
        })
        .await
        .unwrap()
}

#[tokio::test]
async fn a_progress_summary_comes_only_when_gained_changes() {
    let f = fixture();
    f.set_encounter(false).await;
    refill(&f, 70, 100).await;
    // 모든 스탯의 수련 막대를 거의 채워 둔다: 첫 타격에서 +1 이 난다 (하루 +1 이라 그 뒤는 멈춘다).
    f.store
        .run(|state| {
            let almost = PROGRESS_SCALE * 100;
            let training = &mut state.character.training;
            for slot in [
                &mut training.strength,
                &mut training.vitality,
                &mut training.agility,
                &mut training.intellect,
            ] {
                slot.progress = almost;
            }
        })
        .await
        .unwrap();
    send(&f, ActionId::StartTraining, "a").await.unwrap();
    for _ in 0..12 {
        f.time.advance_seconds(1);
        f.settle().await;
    }
    // 시작 요약 뒤, +1 이 난 순간 한 번만 나가고 이후 타격은 같은 요약을 되풀이하지 않는다.
    // 하루 +1 이라 그 뒤 세션은 스스로 멈추고, 멈춤 요약이 한 번 더 나간다.
    assert_eq!(
        gained_counts(&f).await,
        [
            (0, None),
            (1, None),
            (1, Some(TrainingStopReason::WindowClosed))
        ]
    );
}
