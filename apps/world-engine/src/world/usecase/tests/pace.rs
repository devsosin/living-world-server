//! 이동 페이스 시뮬레이션 (SRV-52, D-014 D): 걷기 속도·조우율은 그대로 두고, 노선마다 고정 시드로 이동을 되풀이해
//! 게임·실제(6배속) 소요와 이동당 조우 수(경위별)를 잰다. 표는 `cargo test -p world-engine pace -- --nocapture`.
//! 전투는 "이겼고 피해 없음" 으로 끝내 이동이 자동으로 이어진다 (SRV-62). 접근은 플레이어가 고르는 접촉이라 걷기만 하는
//! 이 시뮬레이션에서는 0 이다.

use std::collections::BTreeMap;

use living_world_domain::ids::LocationId;
use living_world_domain::time::{GameTime, Position};
use living_world_protocol::{
    BattleEndInfo, BattleId, BattleResult, EncounterSource, EventBody, EventSeq,
};
use living_world_rules::movement::{BASE_ROAD_SPEED_KMH, ENCOUNTER_PERCENT_PER_DANGER, plan_move};
use living_world_rules::random::SeededRandom;
use living_world_rules::recovery::{FIELD_REST_PERMILLE, SETTLEMENT_REST_PERMILLE};
use living_world_rules::state::Engagement;

use super::fixture::{START, go};
use crate::clock::{ClockReading, DEFAULT_TIME_SCALE};
use crate::world::repository::builtin_state;
use crate::world::scheduler::JobKind;
use crate::world::types::WorldState;
use crate::world::usecase::act::apply;
use crate::world::usecase::battle::conclude;
use crate::world::usecase::settle::settle_due;

const TRIPS: u64 = 300;
const WEEK_MINUTES: u64 = 7 * 24 * 60;

/// 한 번의 이동 (출발지 → 도착지).
struct Trip {
    game_minutes: u64,
    sources: Vec<EncounterSource>,
    /// 조우 사이(첫 조우는 출발부터)의 게임 분.
    gaps: Vec<u64>,
}

fn reading(now: GameTime) -> ClockReading {
    ClockReading {
        game_time: now,
        time_scale: DEFAULT_TIME_SCALE,
        server_time_ms: 0,
    }
}

fn victory() -> BattleEndInfo {
    BattleEndInfo {
        battle_id: BattleId(1),
        tick: 10,
        result: BattleResult::Victory {
            experience: 0,
            boss_experience: 0,
            gold: 0,
            drops: Vec::new(),
        },
        tamed: Vec::new(),
        unit_records: Vec::new(),
        place: None,
        replay_available: false,
        party: None,
    }
}

/// `from` 에서 `to` 까지 걷는다. 시드가 난수·배회 개체 위치를, 출발 시각이 시간대를 정한다.
fn walk(from: &str, to: &str, seed: u64) -> Trip {
    let mut state: WorldState = builtin_state().unwrap();
    state.jobs.cancel(JobKind::FactionTick);
    state.world_seed = seed;
    state.rng = SeededRandom::new(seed);
    state.character.position = Position::AtNode {
        location: LocationId::new(from),
    };
    let depart = GameTime(START + (seed * 5_821 % WEEK_MINUTES) * 60);
    settle_due(&mut state, depart);
    let version = state.state_version.0;
    let accepted = apply(&mut state, reading(depart), &go(to, version, "trip"));
    assert!(accepted.is_ok(), "{from} → {to}: {accepted:?}");
    let mut seen = 0;
    let mut sources = Vec::new();
    let mut gaps = Vec::new();
    let mut last = depart;
    let mut paused_for = 0;
    let arrived = loop {
        let due = state.jobs.next_due().expect("작업이 남아 있다");
        settle_due(&mut state, due);
        for event in state.events.since(EventSeq(seen)) {
            seen = event.seq.0;
            if let EventBody::EncounterStarted {
                source: Some(source),
                ..
            } = event.body
            {
                sources.push(source);
                gaps.push(due.seconds_since(last) / 60);
                last = due;
                // 전투는 시간이 흐르지 않는다: 이겼다고 치고 끝내면 이동이 이어진다.
                paused_for += 1;
                conclude(&mut state, due, victory(), |_| {});
            }
        }
        if state.travel.is_none() && state.resume.is_none() {
            break due;
        }
        assert!(paused_for < 50, "이동이 끝나지 않는다");
    };
    Trip {
        game_minutes: arrived.seconds_since(depart) / 60,
        sources,
        gaps,
    }
}

fn count(sources: &[EncounterSource], wanted: EncounterSource) -> usize {
    sources.iter().filter(|s| **s == wanted).count()
}

/// (경로 ID, 출발, 도착).
fn routes() -> Vec<(String, String, String)> {
    builtin_state()
        .unwrap()
        .map
        .routes
        .iter()
        .map(|r| (r.id.0.clone(), r.a.0.clone(), r.b.0.clone()))
        .collect()
}

#[test]
fn the_representative_road_trip_is_150_minutes_and_the_pace_constants_are_unchanged() {
    assert_eq!(ENCOUNTER_PERCENT_PER_DANGER, 10);
    assert!((BASE_ROAD_SPEED_KMH - 4.0).abs() < f64::EPSILON);
    let state = builtin_state().unwrap();
    let travel = plan_move(
        &state.map,
        &state.character,
        Engagement::Free,
        &LocationId::new("north_forest"),
        GameTime(START),
    )
    .unwrap();
    // 성문 → 북쪽 숲은 도로 10 km: 4 km/h 로 게임 150 분 (6배속 실제 25 분).
    assert_eq!(travel.total_seconds(), 150 * 60);
}

#[test]
fn same_seed_same_trip() {
    for seed in [1, 7, 42] {
        let a = walk("gate", "north_forest", seed);
        let b = walk("gate", "north_forest", seed);
        assert_eq!((a.game_minutes, a.sources), (b.game_minutes, b.sources));
    }
}

#[test]
#[cfg_attr(not(feature = "slow"), ignore = "slow: cargo test --features slow")]
fn pace_report_per_route() {
    println!(
        "route | game min | real min @6x | trips | encounters/trip (ambush/noticed/approach) | trips with ≥1"
    );
    let mut total: BTreeMap<&str, usize> = BTreeMap::new();
    for (id, from, to) in routes() {
        let trips: Vec<Trip> = (0..TRIPS).map(|seed| walk(&from, &to, seed)).collect();
        let n = trips.len() as f64;
        let game = trips.iter().map(|t| t.game_minutes).sum::<u64>() as f64 / n;
        let all: Vec<EncounterSource> = trips.iter().flat_map(|t| t.sources.clone()).collect();
        let per = |s| count(&all, s) as f64 / n;
        let gaps: Vec<u64> = trips.iter().flat_map(|t| t.gaps.clone()).collect();
        let gap = gaps.iter().sum::<u64>() as f64 / gaps.len().max(1) as f64;
        let any = trips.iter().filter(|t| !t.sources.is_empty()).count() as f64 / n;
        *total.entry("encounters").or_default() += all.len();
        println!(
            "{id} | {game:.0} | {:.1} | {} | {:.2} ({:.2}/{:.2}/{:.2}) | {:.0}% | {gap:.0} ({:.1} real)",
            game / DEFAULT_TIME_SCALE,
            trips.len(),
            all.len() as f64 / n,
            per(EncounterSource::Ambush),
            per(EncounterSource::Noticed),
            per(EncounterSource::Approach),
            any * 100.0,
            gap / DEFAULT_TIME_SCALE
        );
        assert!(game > 0.0);
    }
    // 휴식: 최대의 `percent`% 에서 가득까지 (게임 분 = 부족분 ‰ ÷ 분당 ‰).
    for percent in [10u32, 30, 50] {
        let missing = u32::from(100 - percent as u8) * 10;
        let field = missing.div_ceil(FIELD_REST_PERMILLE);
        let settlement = missing.div_ceil(SETTLEMENT_REST_PERMILLE);
        println!(
            "rest {percent}% → full | field {field} game min ({:.1} real) | settlement {settlement} game min ({:.1} real)",
            f64::from(field) / DEFAULT_TIME_SCALE,
            f64::from(settlement) / DEFAULT_TIME_SCALE
        );
    }
    assert!(total["encounters"] > 0);
}
