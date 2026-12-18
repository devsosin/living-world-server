//! 수련 시험 (design/33, SRV-191): 허수아비·걷기·피격·회피·MP 스킬이 스탯 막대를 채우고,
//! 레벨별 상한·하루 +1·요청 간격·재시작 따라잡기 규칙이 어뷰징을 막는다.

use living_world_domain::character::Character;
use living_world_domain::character::Stamina;
use living_world_domain::ids::ItemId;
use living_world_domain::stats::StatId;
use living_world_domain::time::GameTime;
use living_world_protocol::{ActionId, ErrorCode, EventBody, EventSeq, SpecialActionKind};

use super::fixture::{Fixture, fixture, go, request};
use super::outcome::{fight, world};
use crate::world::errors::WorldError;
use crate::world::repository::ClientSignal;
use crate::world::types::WorldState;
use crate::world::usecase::outcome::apply;
use crate::world::usecase::snapshot;

async fn strike(f: &Fixture, key: &str) -> Result<(), WorldError> {
    let version = f.version().await.0;
    f.act(request(ActionId::TrainDummy, None, version, key))
        .await
}

async fn refill_and_level(f: &Fixture, level: u32) {
    f.store
        .run(move |state| {
            state.character.level = level;
            state.character.stamina = Some(Stamina {
                current: 100,
                max: 100,
            });
            state.stamina_mark = state_time(state);
        })
        .await
        .unwrap();
}

fn state_time(state: &WorldState) -> GameTime {
    state.stamina_mark
}

#[tokio::test]
async fn a_hundred_dummy_strikes_give_one_strength_once_a_day_and_never_past_the_level_cap() {
    let f = fixture();
    f.set_encounter(false).await;
    refill_and_level(&f, 1).await;
    let mut gained_at = None;
    for strike_no in 0..130u32 {
        if strike_no % 40 == 0 {
            refill_and_level(&f, 1).await;
        }
        f.time.advance_seconds(2);
        strike(&f, &format!("s{strike_no}")).await.unwrap();
        let strength = f
            .store
            .run(|s| s.character.trained.get(StatId::Str))
            .await
            .unwrap();
        if strength == 1 && gained_at.is_none() {
            gained_at = Some(strike_no + 1);
        }
    }
    assert_eq!(gained_at, Some(100), "허수아비 100타에 힘 +1");
    let events = f.store.run(|s| s.events.since(EventSeq(0))).await.unwrap();
    assert!(events.iter().any(|e| matches!(
        &e.body,
        EventBody::StatTrained { stat: StatId::Str, total: _, changes } if !changes.is_empty()
    )));
    // 레벨 1 의 상한은 +1 이고 같은 날 하루 +1 이다: 30번을 더 쳐도 막대가 차지 않는다.
    let (progress, trained) = f
        .store
        .run(|s| {
            (
                s.character.training.strength.progress,
                s.character.trained.get(StatId::Str),
            )
        })
        .await
        .unwrap();
    assert_eq!((progress, trained), (0, 1));
    // 스냅샷에는 수련 카운터·임계·상한·남은 횟수가 없다 (D-160).
    let snap = snapshot(&f.store, f.clock.clone(), Default::default())
        .await
        .unwrap();
    let json = serde_json::to_value(&snap.character).unwrap();
    assert!(json.get("training").is_none());
}

#[tokio::test]
async fn striking_too_fast_is_on_cooldown_and_automation_cannot_outrun_stamina() {
    let f = fixture();
    f.set_encounter(false).await;
    strike(&f, "a").await.unwrap();
    let error = strike(&f, "b").await.unwrap_err();
    let WorldError::Rejected(error) = error else {
        panic!()
    };
    assert_eq!(error.code, ErrorCode::OnCooldown);
    // 간격을 지켜도 스태미나 최대치(125 = 62타)를 넘으면 막힌다.
    for strike_no in 0..80 {
        f.time.advance_seconds(2);
        if strike(&f, &format!("k{strike_no}")).await.is_err() {
            let count = f
                .store
                .run(|s| s.character.stamina)
                .await
                .unwrap()
                .unwrap()
                .current;
            assert!(count < 2);
            return;
        }
    }
    panic!("스태미나가 바닥나야 한다");
}

#[tokio::test]
async fn training_ground_actions_are_special_actions_only_while_standing_at_the_ground() {
    let f = fixture();
    f.set_encounter(false).await;
    refill_and_level(&f, 1).await;
    let ids = |snap: &living_world_protocol::Snapshot| -> Vec<String> {
        snap.special_actions
            .iter()
            .filter(|a| a.kind == SpecialActionKind::Training)
            .map(|a| a.id.clone())
            .collect()
    };
    let snap = snapshot(&f.store, f.clock.clone(), Default::default())
        .await
        .unwrap();
    assert_eq!(ids(&snap), ["sa_train_dummy", "sa_start_training"]);
    // 알림 이벤트는 없다 (장소에 묶인 상시 행동).
    let events = f.store.run(|s| s.events.since(EventSeq(0))).await.unwrap();
    assert!(
        !events
            .iter()
            .any(|e| matches!(e.body, EventBody::SpecialActionOffered { .. }))
    );
    f.act(request(
        ActionId::StartTraining,
        None,
        snap.state_version.0,
        "s",
    ))
    .await
    .unwrap();
    let snap = snapshot(&f.store, f.clock.clone(), Default::default())
        .await
        .unwrap();
    assert_eq!(ids(&snap), ["sa_stop_training"]);
    f.act(request(
        ActionId::StopTraining,
        None,
        snap.state_version.0,
        "t",
    ))
    .await
    .unwrap();
    let snap = snapshot(&f.store, f.clock.clone(), Default::default())
        .await
        .unwrap();
    f.act(go("north_forest", snap.state_version.0, "m"))
        .await
        .unwrap();
    let snap = snapshot(&f.store, f.clock.clone(), Default::default())
        .await
        .unwrap();
    assert!(ids(&snap).is_empty());
}

#[tokio::test]
async fn the_dummy_is_only_offered_in_a_settlement_and_not_while_moving() {
    let f = fixture();
    f.set_encounter(false).await;
    let snap = snapshot(&f.store, f.clock.clone(), Default::default())
        .await
        .unwrap();
    assert!(snap.available_actions.contains(&ActionId::TrainDummy));
    f.act(go("north_forest", snap.state_version.0, "m"))
        .await
        .unwrap();
    let snap = snapshot(&f.store, f.clock.clone(), Default::default())
        .await
        .unwrap();
    assert!(!snap.available_actions.contains(&ActionId::TrainDummy));
    let version = snap.state_version.0;
    let error = f
        .act(request(ActionId::TrainDummy, None, version, "z"))
        .await
        .unwrap_err();
    let WorldError::Rejected(error) = error else {
        panic!()
    };
    assert_eq!(error.code, ErrorCode::InvalidAction);
}

#[tokio::test]
async fn walking_trains_vitality_but_not_during_restart_catch_up() {
    let f = fixture();
    f.set_encounter(false).await;
    f.act(go("north_forest", 1, "a")).await.unwrap();
    f.time.advance_seconds(300);
    f.settle().await;
    let walked = f
        .store
        .run(|s| s.character.training.vitality.progress)
        .await
        .unwrap();
    // 걸은 1800초 × 초당 5 = 9000.
    assert_eq!(walked, 9_000);
    // 재시작 따라잡기 중에는 단련(걷기)은 세어도 수련 막대는 오르지 않는다.
    f.store.run(|s| s.catching_up = true).await.unwrap();
    let version = f.version().await.0;
    f.act(go("gate", version, "b")).await.unwrap();
    f.time.advance_seconds(300);
    f.settle().await;
    let (vit, passive) = f
        .store
        .run(|s| {
            (
                s.character.training.vitality.progress,
                s.character.passives.walking_minutes(),
            )
        })
        .await
        .unwrap();
    assert_eq!(vit, 9_000);
    assert_eq!(passive, 60);
}

#[test]
fn a_battle_fills_strength_vitality_and_agility_bars_from_the_players_own_actions() {
    let mut state = world("orc_scout");
    state.character.equipment.weapon = Some(ItemId::new("worn_sword"));
    let report = fight(&mut state, &[]);
    let counters = report
        .state
        .units
        .iter()
        .find(|u| u.is_player_character)
        .unwrap()
        .counters;
    apply(&mut state, &report);
    let training = state.character.training;
    // 실전 근접 적중은 힘, 피격은 체력, 회피는 민첩 막대를 채운다 (부대 유닛의 행동은 세지 않는다).
    assert_eq!(
        training.strength.progress,
        u64::from(counters.attack_hits) * 720
    );
    assert_eq!(
        training.vitality.progress,
        u64::from(counters.hits_taken.min(30)) * 1_800
    );
    assert_eq!(
        training.agility.progress,
        u64::from(counters.evades.min(20)) * 2_400
    );
    assert!(counters.attack_hits > 0);
}

#[test]
fn mp_skills_and_staff_strikes_fill_intellect_with_per_battle_limits() {
    use crate::world::usecase::activity::{Activity, apply as record};
    use living_world_domain::item::WeaponType;
    let mut state = world("orc_scout");
    // 한 전투에 MP 스킬 100번이 기록돼도 15번까지만 센다 (80번에 +1 이므로 15 × 4500).
    record(&mut state, Activity::MpSkills { count: 100 });
    assert_eq!(state.character.training.intellect.progress, 15 * 4_500);
    // 지팡이로 허수아비를 60번 치면 지능 +1 (T = 60), 힘 막대는 건드리지 않는다.
    let mut staff = world("orc_scout");
    for _ in 0..60 {
        record(
            &mut staff,
            Activity::DummyStrike {
                weapon: Some(WeaponType::Staff),
            },
        );
    }
    assert_eq!(staff.character.trained.get(StatId::Int), 1);
    assert_eq!(staff.character.training.strength.progress, 0);
}

#[test]
fn training_state_survives_a_save_and_load() {
    let mut state = world("orc_scout");
    state.character.training.strength.progress = 1_234;
    state.character.training.strength.last_gain_day = Some(731);
    state.character.trained = state.character.trained.with_added(StatId::Str, 1);
    let json = serde_json::to_string(&state.character).unwrap();
    let loaded: Character = serde_json::from_str(&json).unwrap();
    assert_eq!(loaded.training, state.character.training);
    assert_eq!(loaded.trained, state.character.trained);
}

/// 접속 표식을 켠 상태: 신호가 없으면 접속이 아니다 (design/34 D-144).
async fn track_presence(f: &Fixture) {
    let clock = f.clock.clone();
    f.store
        .run(move |state| state.signal = ClientSignal::tracked(clock))
        .await
        .unwrap();
}

#[tokio::test]
async fn battle_activity_counts_only_while_connected() {
    use crate::world::usecase::activity::{Activity, apply as record};
    let f = fixture();
    let clock = f.clock.clone();
    let (disconnected, connected, hits_passive) = f
        .store
        .run(move |state| {
            state.signal = ClientSignal::tracked(clock);
            // 접속이 끊긴 전투(자동 조종)의 회피·피격은 수련도 단련도 올리지 않는다.
            record(state, Activity::Evades { count: 10 });
            record(state, Activity::HitsTaken { hits: 10 });
            let disconnected = state.character.training.agility.progress
                + state.character.training.vitality.progress;
            state.signal.touch();
            record(state, Activity::Evades { count: 10 });
            record(state, Activity::HitsTaken { hits: 10 });
            (
                disconnected,
                state.character.training.agility.progress,
                state.character.passives.toughness_hits,
            )
        })
        .await
        .unwrap();
    assert_eq!(disconnected, 0);
    assert_eq!(connected, 10 * 2_400);
    assert_eq!(hits_passive, 10);
}

#[tokio::test]
async fn travel_counts_only_the_time_that_overlaps_a_connected_span() {
    let f = fixture();
    f.set_encounter(false).await;
    track_presence(&f).await;
    // 출발 순간의 신호는 120 실제 초 × 배율만큼의 게임 시간을 덮는다: 걸은 1800 게임 초 중 720 초만 센다.
    f.store.run(|s| s.signal.touch()).await.unwrap();
    f.act(go("north_forest", 1, "a")).await.unwrap();
    f.time.advance_seconds(300);
    f.settle().await;
    let (progress, minutes) = f
        .store
        .run(|s| {
            (
                s.character.training.vitality.progress,
                s.character.passives.walking_minutes(),
            )
        })
        .await
        .unwrap();
    assert_eq!(progress, 720 * 5);
    assert_eq!(minutes, 12);
}

#[tokio::test]
async fn travel_without_any_signal_trains_nothing() {
    let f = fixture();
    f.set_encounter(false).await;
    track_presence(&f).await;
    f.act(go("north_forest", 1, "a")).await.unwrap();
    f.time.advance_seconds(300);
    f.settle().await;
    let progress = f
        .store
        .run(|s| s.character.training.vitality.progress)
        .await
        .unwrap();
    assert_eq!(progress, 0);
}

/// 시간 배율 3000(8702 와 같다)에서도 하루 +1 상한은 게임 날짜 기준이다 (#405): 막대가 이미 가득 찬 스탯에 하루 여러 번
/// 쳐도 그 게임 날에는 한 번만 오르고, 날이 바뀌면 다시 한 번 오른다. 실제 시간으로 기다리지 않고 수동 시계로 흘린다.
#[tokio::test]
async fn the_daily_cap_counts_game_days_at_time_scale_3000() {
    use std::collections::BTreeMap;

    use super::fixture::fixture_at_scale;
    use living_world_domain::character::PROGRESS_SCALE;

    const SECONDS_PER_DAY: u64 = 86_400;
    let f = fixture_at_scale(3000.0);
    f.set_encounter(false).await;
    refill_and_level(&f, 100).await;
    // 게임 날짜 → 그날 오른 힘 포인트 수.
    let mut gains: BTreeMap<u64, u32> = BTreeMap::new();
    let mut strikes = 0u32;
    for day in 0..6u32 {
        for hit in 0..5u32 {
            // 막대를 가득 채워 두고 같은 날 여러 번 친다: 상한이 아니면 매번 +1 이 나야 한다.
            f.store
                .run(|s| s.character.training.strength.progress = PROGRESS_SCALE * 1_000)
                .await
                .unwrap();
            refill_and_level(&f, 100).await;
            // 요청 간격은 실제 0.5 초(= 게임 1500초): 600ms 씩 흘린다.
            f.time.advance_ms(600);
            let before = trained_strength(&f).await;
            // 시간이 흐르며 서버가 먼저 상태를 갱신하면 첫 요청은 낡은 버전일 수 있다: 한 번 더 보낸다.
            let key = format!("d{day}h{hit}");
            if strike(&f, &key).await.is_err() {
                strike(&f, &format!("{key}b")).await.unwrap();
            }
            strikes += 1;
            let (after, at) = f
                .store
                .run(|s| (s.character.trained.get(StatId::Str), s.stamina_mark.0))
                .await
                .unwrap();
            *gains.entry(at / SECONDS_PER_DAY).or_default() += after - before;
        }
        // 다음 게임 날 쪽으로: 실제 29 초 = 게임 87000 초.
        f.time.advance_seconds(29);
    }
    assert_eq!(strikes, 30);
    assert!(gains.len() >= 6, "여러 게임 날을 건넜다: {gains:?}");
    assert!(
        gains.values().all(|&gain| gain == 1),
        "게임 날마다 정확히 +1: {gains:?}"
    );
    assert_eq!(
        trained_strength(&f).await,
        u32::try_from(gains.len()).unwrap()
    );
}

async fn trained_strength(f: &Fixture) -> u32 {
    f.store
        .run(|s| s.character.trained.get(StatId::Str))
        .await
        .unwrap()
}
