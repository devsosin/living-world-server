//! 숨은 단련치 (design/35 §2, D-154 A, SRV-422): 정문 훈련장 근접 타격 25타가 숨은 힘 1점이고, 점수는 서버만 알며,
//! 접속 없는 타격·창 밖 타격은 오르지 않고, 자동 수련은 숨은 점수가 오를 수 있는 동안 계속된다.

use living_world_domain::character::{Character, HiddenProgress, Stamina};
use living_world_domain::ids::LocationId;
use living_world_domain::item::WeaponType;
use living_world_domain::stats::StatId;
use living_world_domain::time::{GameTime, Position};
use living_world_protocol::{ActionId, EventBody, EventSeq, TrainingStopReason};
use living_world_rules::training::level_cap;

use super::fixture::{Fixture, fixture, request};
use crate::world::errors::WorldError;
use crate::world::repository::{ClientSignal, builtin_state};
use crate::world::types::WorldState;
use crate::world::usecase::activity::{Activity, apply};
use crate::world::usecase::snapshot;

const DAY: u64 = 86_400;

fn at(state: &mut WorldState, place: &'static str, level: u32) {
    state.character.level = level;
    state.character.position = Position::AtNode {
        location: LocationId::new(place),
    };
}

fn strike(state: &mut WorldState, day: u64, weapon: Option<WeaponType>) {
    state.activity_time = GameTime(day * DAY + 100);
    apply(state, Activity::DummyStrike { weapon });
}

fn points(character: &Character) -> u32 {
    character.hidden_points("kingdom")
}

fn world_at_gate(level: u32) -> WorldState {
    let mut state = builtin_state().unwrap();
    at(&mut state, "gate", level);
    state
}

#[test]
fn twenty_five_melee_strikes_at_the_gate_give_a_hidden_point_beside_the_visible_bar() {
    let mut state = world_at_gate(5);
    for _ in 0..24 {
        strike(&mut state, 3, None);
    }
    assert_eq!(points(&state.character), 0);
    strike(&mut state, 3, None);
    assert_eq!(points(&state.character), 1);
    // 같은 타격이 보이는 수련 막대도 채운다 (별도 풀이라 서로를 쓰지 않는다).
    assert_eq!(state.character.training.strength.progress, 25 * 3_600);
    assert_eq!(state.character.trained.get(StatId::Str), 0);
}

#[tokio::test]
async fn strikes_outside_the_window_or_without_a_connection_add_nothing_hidden() {
    let mut elsewhere = world_at_gate(5);
    at(&mut elsewhere, "arden_farm", 5);
    let mut too_high = world_at_gate(21);
    let mut staff = world_at_gate(5);
    let mut offline = world_at_gate(5);
    let clock = fixture().clock;
    offline.signal = ClientSignal::tracked(clock);
    let mut catching_up = world_at_gate(5);
    catching_up.catching_up = true;
    for _ in 0..100 {
        strike(&mut elsewhere, 3, None);
        strike(&mut too_high, 3, None);
        strike(&mut staff, 3, Some(WeaponType::Staff));
        strike(&mut offline, 3, None);
        strike(&mut catching_up, 3, None);
    }
    for state in [&elsewhere, &too_high, &staff, &offline, &catching_up] {
        assert!(state.character.hidden.is_empty());
    }
    // 단계 장소로 돌아오면 다시 오른다 (D-153 A).
    at(&mut elsewhere, "gate", 5);
    for _ in 0..25 {
        strike(&mut elsewhere, 3, None);
    }
    assert_eq!(points(&elsewhere.character), 1);
}

#[test]
fn the_pool_stops_at_the_day_cap_then_the_stage_cap_and_the_points_stay_after_the_window_closes() {
    let mut state = world_at_gate(5);
    let baseline = state.character.stat_totals(21);
    for _ in 0..(25 * 21) {
        strike(&mut state, 3, None);
    }
    assert_eq!(points(&state.character), 20, "하루 +20");
    for _ in 0..(25 * 21) {
        strike(&mut state, 4, None);
    }
    assert_eq!(points(&state.character), 40, "단계 상한 40");
    for _ in 0..(25 * 5) {
        strike(&mut state, 5, None);
    }
    assert_eq!(points(&state.character), 40);
    // 레벨이 구간을 넘어 창이 닫혀도 얻은 점수는 영구히 쓰인다.
    at(&mut state, "gate", 21);
    assert_eq!(points(&state.character), 40);
    assert_eq!(
        state.character.stat_totals(21).strength,
        baseline.strength + state.character.trained.get(StatId::Str) + 10
    );
}

#[tokio::test]
async fn the_snapshot_shows_a_coarse_tier_and_phrase_and_never_the_number() {
    let f = fixture();
    f.store
        .run(|state| {
            at(state, "gate", 5);
            for _ in 0..(25 * 14) {
                strike(state, 3, None);
            }
        })
        .await
        .unwrap();
    let view = snapshot(&f.store, f.clock.clone(), Default::default())
        .await
        .unwrap();
    let window = view.character.training_window.clone().unwrap();
    assert_eq!(window.hidden_tier, 2);
    assert_eq!(window.hidden_phrase, "휘두르는 팔에 힘이 실린다");
    let json = serde_json::to_value(&view).unwrap();
    let keys: Vec<&str> = json["character"]["training_window"]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    let mut sorted = keys.clone();
    sorted.sort_unstable();
    assert_eq!(
        sorted,
        [
            "hidden_phrase",
            "hidden_tier",
            "level_range",
            "open",
            "stage_id"
        ]
    );
    // 점수·내역은 어느 곳에도 없다: 구성에는 수련 줄(`trained`)이 없고 보이는 수련 +1 과 숨은 단련 +3(14점 = 힘 3)이 합계에만 녹아 있다.
    let text = json.to_string();
    assert!(!text.contains("hidden_str") && !text.contains("day_points"));
    let strength = view
        .character
        .base_stats
        .iter()
        .find(|entry| entry.id == StatId::Str)
        .unwrap();
    assert!(!text.contains("\"trained\""), "스탯 구성에 수련 줄이 없다");
    assert_eq!(
        strength.total,
        strength.base + strength.growth + strength.allocated + 1 + 3
    );
    let parts: i64 = view
        .character
        .attributes
        .iter()
        .map(|entry| {
            entry.parts.iter().map(|part| part.value).sum::<i64>() - i64::from(entry.value)
        })
        .sum();
    assert_eq!(parts, 0, "능력치 구성의 합은 값과 같다");
}

#[test]
fn hidden_points_survive_a_save_and_old_saves_start_at_zero() {
    let mut state = world_at_gate(5);
    for _ in 0..50 {
        strike(&mut state, 3, None);
    }
    let json = serde_json::to_string(&state.character).unwrap();
    let loaded: Character = serde_json::from_str(&json).unwrap();
    assert_eq!(loaded.hidden, state.character.hidden);
    let mut value = serde_json::to_value(&state.character).unwrap();
    value.as_object_mut().unwrap().remove("hidden");
    let old: Character = serde_json::from_value(value).unwrap();
    assert!(old.hidden.is_empty());
}

async fn auto_ready(f: &Fixture, level: u32) {
    f.set_encounter(false).await;
    f.store
        .run(move |state| {
            at(state, "gate", level);
            state.character.stamina = Some(Stamina {
                current: 100,
                max: 100,
            });
            // 보이는 수련은 이미 레벨 상한이다 (힘 +1 은 레벨 1~9 의 상한).
            state.character.trained = state
                .character
                .trained
                .with_added(StatId::Str, level_cap_of(level));
        })
        .await
        .unwrap();
}

fn level_cap_of(level: u32) -> u32 {
    level_cap(level)
}

async fn start(f: &Fixture, key: &str) -> Result<(), WorldError> {
    f.settle().await;
    let version = f.version().await.0;
    f.act(request(ActionId::StartTraining, None, version, key))
        .await
}

async fn last_stop(f: &Fixture) -> Option<TrainingStopReason> {
    f.store
        .run(|s| s.events.since(EventSeq(0)))
        .await
        .unwrap()
        .iter()
        .rev()
        .find_map(|event| match &event.body {
            EventBody::TrainingProgress { stopped, .. } => Some(*stopped),
            _ => None,
        })
        .flatten()
}

#[tokio::test]
async fn auto_training_goes_on_for_the_hidden_pool_after_the_visible_bar_is_capped() {
    let f = fixture();
    auto_ready(&f, 5).await;
    start(&f, "a").await.unwrap();
    for _ in 0..15 {
        f.time.advance_seconds(1);
        f.settle().await;
    }
    let (running, hits_points) = f
        .store
        .run(|s| {
            (
                s.auto_training.is_some(),
                s.character
                    .hidden
                    .first()
                    .map_or(0, |progress| progress.hits),
            )
        })
        .await
        .unwrap();
    let stop = last_stop(&f).await;
    assert!(
        running,
        "보이는 수련이 막혀도 숨은 점수가 남았으면 계속 친다: {stop:?}"
    );
    assert!(hits_points >= 1, "타수가 숨은 풀에 쌓인다: {hits_points}");
}

#[tokio::test]
async fn auto_training_stops_with_hidden_capped_and_window_closed() {
    let f = fixture();
    auto_ready(&f, 5).await;
    start(&f, "a").await.unwrap();
    f.store
        .run(|s| {
            let stage = s.catalog.training_stages[0].clone();
            s.character.hidden.clear();
            s.character.hidden.push(HiddenProgress {
                stage: stage.id,
                stat: StatId::Str,
                points: stage.point_cap,
                hits: 0,
                day: 0,
                day_points: 0,
            });
        })
        .await
        .unwrap();
    for _ in 0..30 {
        f.time.advance_seconds(1);
        f.settle().await;
    }
    assert_eq!(last_stop(&f).await, Some(TrainingStopReason::HiddenCapped));
    // 레벨이 구간을 넘으면 켜자마자 창이 닫혔다고 거절한다.
    auto_ready(&f, 21).await;
    assert!(start(&f, "b").await.is_err());
    f.store.run(|s| s.auto_training = None).await.unwrap();
}
