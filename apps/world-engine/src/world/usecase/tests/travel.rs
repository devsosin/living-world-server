//! 이동 서술(D-013): 같은 게임 시간이면 같은 줄, 빈도 제한, 근거 규칙, 재현성.
//! 대표 경로는 실제 지도의 성문 → 북쪽 숲(약 10 km)이다. 조우는 막아 서술만 본다.

use std::sync::Arc;

use living_world_domain::ids::LocationId;
use living_world_domain::roamer::{
    Attitude, Roamer, RoamerAnchor, RoamerId, RoamerKind, RoamerSize,
};
use living_world_domain::time::GameTime;
use living_world_protocol::{EventBody, EventSeq, Narration, NarrationTrigger};

use super::fixture::{Fixture, START, go};
use crate::clock::{ManualTime, ScaledClock};
use crate::world::repository::{WorldStore, builtin_state};
use crate::world::types::WorldState;
use crate::world::usecase::travel_log::evaluate;

const TEN_GAME_MINUTES: u64 = 600;

/// 조우가 없는 월드: 모든 경로 위험도 0, 먼저 발견도 쿨다운으로 막는다.
fn calm_world(seed: u64) -> WorldState {
    let mut state = builtin_state().unwrap();
    state.world_seed = seed;
    // 개체가 먼저 발견하는 조우도 막는다 (쿨다운이 영원히 풀리지 않는 월드).
    state.encounter_cooldown_until = Some(GameTime(u64::MAX));
    for route in &mut state.map.routes {
        route.danger = 0;
    }
    // 이동 서술 시험이다: 자동 발견(탐색 게이지)이 만드는 줄이 섞이지 않게 체인을 드러난 상태로 둔다.
    for trail in state.catalog.trails.clone() {
        state.character.exploration.entry_mut(&trail.id).exposed = true;
    }
    state
}

fn fixture_with(state: WorldState, scale: f64) -> Fixture {
    let time = Arc::new(ManualTime::new());
    let clock = Arc::new(ScaledClock::new(time.clone(), GameTime(START), scale));
    Fixture {
        store: WorldStore::spawn(state),
        clock,
        time,
    }
}

async fn lines(f: &Fixture) -> Vec<Narration> {
    f.store
        .run(|state| {
            state
                .events
                .since(EventSeq(0))
                .into_iter()
                .filter_map(|event| match event.body {
                    EventBody::Narration(narration) => Some(narration),
                    _ => None,
                })
                .collect()
        })
        .await
        .unwrap()
}

/// 성문 → 북쪽 숲을 끝까지 걷는다. `jump` 면 게임 10분 단위, 아니면 도착 시각까지 한 번에 건넌다.
async fn walk(f: &Fixture, scale: f64, jump: bool) -> Vec<Narration> {
    // 시작 시각에 따라 세력 틱이 먼저 지나가 버전이 올라 있을 수 있다: 만기 작업을 먼저 정산하고 버전을 읽는다.
    f.settle().await;
    let version = f.version().await.0;
    f.act(go("north_forest", version, "walk")).await.unwrap();
    let total = f
        .store
        .run(|state| state.travel.as_ref().unwrap().total_seconds())
        .await
        .unwrap();
    let real_total = (total as f64 / scale).ceil() as u64 + 1;
    if jump {
        f.time.advance_seconds(real_total);
        f.settle().await;
    } else {
        let step = (TEN_GAME_MINUTES as f64 / scale) as u64;
        let mut spent = 0;
        while spent < real_total {
            f.time.advance_seconds(step);
            f.settle().await;
            spent += step;
        }
    }
    lines(f).await
}

async fn calm_walk(scale: f64, jump: bool) -> Vec<Narration> {
    let f = fixture_with(calm_world(0x4C57_0001), scale);
    walk(&f, scale, jump).await
}

#[tokio::test]
async fn the_representative_walk_has_lines_but_never_more_than_one_per_eight_minutes() {
    let lines = calm_walk(6.0, false).await;
    assert!(lines.len() >= 3, "{lines:#?}");
    let f = fixture_with(calm_world(0x4C57_0001), 6.0);
    f.act(go("north_forest", 1, "walk")).await.unwrap();
    let total_minutes = f
        .store
        .run(|s| s.travel.as_ref().unwrap().total_seconds() / 60)
        .await
        .unwrap();
    assert!(
        lines.len() as u64 <= total_minutes / 8 + 1,
        "{} lines in {total_minutes} min",
        lines.len()
    );
}

#[tokio::test]
async fn the_first_hundred_minutes_have_at_most_twelve_lines() {
    let f = fixture_with(calm_world(0x4C57_0001), 6.0);
    f.act(go("north_forest", 1, "walk")).await.unwrap();
    f.time.advance_seconds(100 * 60 / 6);
    f.settle().await;
    assert!(lines(&f).await.len() <= 12);
}

#[tokio::test]
async fn the_gap_between_two_lines_is_at_least_eight_game_minutes() {
    let f = fixture_with(calm_world(0x4C57_0001), 6.0);
    f.act(go("north_forest", 1, "walk")).await.unwrap();
    let stamps = f
        .store
        .run(|state| {
            let mut stamps = Vec::new();
            let mut seen = 0;
            for minute in (2..=150).step_by(2) {
                let now = GameTime(START + minute * 60);
                evaluate(state, now);
                let count = state.events.since(EventSeq(0)).len() - 1; // 이동 시작 이벤트 제외
                if count > seen {
                    stamps.push((minute, count - seen));
                    seen = count;
                }
            }
            assert_eq!(state.travel_log.walk.lines as usize, seen);
            stamps
        })
        .await
        .unwrap();
    assert!(!stamps.is_empty());
    for pair in stamps.windows(2) {
        assert!(pair[1].0 - pair[0].0 >= 8, "{stamps:?}");
    }
    assert!(stamps.iter().all(|(_, n)| *n == 1), "{stamps:?}");
}

#[tokio::test]
async fn six_times_and_sixty_times_speed_and_a_catch_up_give_the_same_lines() {
    let six = calm_walk(6.0, false).await;
    let sixty = calm_walk(60.0, false).await;
    let jumped = calm_walk(6.0, true).await;
    assert_eq!(six, sixty);
    assert_eq!(six, jumped);
}

#[tokio::test]
async fn the_same_seed_and_walk_give_the_same_text() {
    assert_eq!(calm_walk(6.0, false).await, calm_walk(6.0, false).await);
}

#[tokio::test]
async fn narration_raises_seq_but_not_state_version() {
    let f = fixture_with(calm_world(0x4C57_0001), 6.0);
    walk(&f, 6.0, false).await;
    f.store
        .run(|state| {
            let events = state.events.since(EventSeq(0));
            for (i, event) in events.iter().enumerate() {
                assert_eq!(event.seq.0, i as u64 + 1);
                if matches!(event.body, EventBody::Narration(_)) {
                    assert_eq!(event.state_version, events[i - 1].state_version);
                }
            }
            assert!(
                events
                    .iter()
                    .any(|e| matches!(e.body, EventBody::Narration(_)))
            );
        })
        .await
        .unwrap();
}

#[tokio::test]
async fn lines_stay_grounded_in_what_the_server_knows() {
    let lines = calm_walk(6.0, false).await;
    let total: f64 = 10.0;
    for line in &lines {
        // 좌표 흔적·날씨·소리 단어가 없다.
        assert!(!line.text.contains('('), "{}", line.text);
        for word in ["비가", "바람", "안개", "소리", "냄새"] {
            assert!(!line.text.contains(word), "{}", line.text);
        }
        match line.trigger {
            NarrationTrigger::TerrainChange => assert!(line.terrain.is_some()),
            NarrationTrigger::Progress => {
                assert!(line.remaining_km.is_some_and(|km| km > 0.0 && km <= total));
            }
            NarrationTrigger::LandmarkPassed => assert!(line.location_id.is_some()),
            NarrationTrigger::TravellerSeen => {
                assert_eq!(line.variant.as_deref(), Some("meeting"));
            }
            _ => {}
        }
    }
    // 지형 바뀜 서술은 실제 지도에 있는 지형(평지 → 숲)만 말한다.
    assert!(
        lines
            .iter()
            .any(|l| l.trigger == NarrationTrigger::TerrainChange)
    );
}

fn monster_at(place: &str, id: u32) -> Roamer {
    Roamer {
        id: RoamerId(id),
        kind: RoamerKind::MonsterGroup,
        anchor: RoamerAnchor::Location {
            location: LocationId::new(place),
            radius_km: 0.5,
        },
        name: "늑대 무리".to_owned(),
        species: None,
        size: RoamerSize::Few,
        attitude: Attitude::Hostile,
        faction: None,
        respawn_at: None,
    }
}

#[tokio::test]
async fn a_monster_beyond_perception_is_never_mentioned() {
    // 도로에서 멀리 떨어진 야영지의 무리뿐: 지각 범위(1.5R)에 들지 않는다.
    let mut state = calm_world(7);
    state.roamers = vec![monster_at("redfang_camp", 1)];
    let f = fixture_with(state, 6.0);
    let lines = walk(&f, 6.0, false).await;
    assert!(
        lines
            .iter()
            .all(|l| l.trigger != NarrationTrigger::SignAhead),
        "{lines:#?}"
    );
    assert!(lines.iter().all(|l| !l.text.contains("늑대")));
}

#[tokio::test]
async fn a_sign_ahead_speaks_about_the_trace_only_never_the_monster() {
    // 북쪽 숲 어귀의 무리 하나: 성문에서 북쪽으로 걸어가면 흔적이 앞쪽에서 보인다.
    let mut state = calm_world(7);
    state.roamers = vec![monster_at("north_forest", 1)];
    let f = fixture_with(state, 6.0);
    let lines = walk(&f, 6.0, false).await;
    let signs: Vec<_> = lines
        .iter()
        .filter(|l| l.trigger == NarrationTrigger::SignAhead)
        .collect();
    assert!(!signs.is_empty(), "{lines:#?}");
    for sign in signs {
        assert!(
            ["발자국", "연기", "꺾인 가지"]
                .iter()
                .any(|label| sign.text.contains(label)),
            "{}",
            sign.text
        );
        for secret in ["늑대", "무리", "고블린", "오크", "멧돼지"] {
            assert!(!sign.text.contains(secret), "{}", sign.text);
        }
    }
}

#[tokio::test]
async fn a_traveller_is_met_at_most_once_per_two_hours() {
    let f = fixture_with(calm_world(0x4C57_0001), 6.0);
    let lines = walk(&f, 6.0, false).await;
    let meetings = lines
        .iter()
        .filter(|l| l.trigger == NarrationTrigger::TravellerSeen)
        .count();
    // 한 이동(약 2.5 시간)에 같은 개체와는 많아야 두 번이다.
    assert!(meetings <= 2, "{lines:#?}");
}

#[tokio::test]
async fn progress_is_spoken_at_most_twice_per_move_and_not_for_short_moves() {
    let lines = calm_walk(6.0, false).await;
    assert!(
        lines
            .iter()
            .filter(|l| l.trigger == NarrationTrigger::Progress)
            .count()
            <= 2
    );
    // 실제 지도의 성문 → 농장은 짧아서(약 11 km 미만이어도 3 km 이상이면 말한다) 시험용으로 줄인다.
    let mut state = calm_world(1);
    state.map.locations[1].point.y = 69.0; // 1 km: 3 km 미만
    let f = fixture_with(state, 6.0);
    let lines = walk(&f, 6.0, false).await;
    assert!(
        lines
            .iter()
            .all(|l| l.trigger != NarrationTrigger::Progress)
    );
}

#[tokio::test]
async fn cancelling_leaves_the_walked_part_narrated_before_the_cancel_event() {
    let f = fixture_with(calm_world(0x4C57_0001), 6.0);
    f.act(go("north_forest", 1, "walk")).await.unwrap();
    f.time.advance_seconds(60 * 60 / 6); // 게임 60분
    f.act(super::fixture::request(
        living_world_protocol::ActionId::CancelMove,
        None,
        2,
        "stop",
    ))
    .await
    .unwrap();
    let kinds = f
        .store
        .run(|state| {
            state
                .events
                .since(EventSeq(0))
                .iter()
                .map(|e| matches!(e.body, EventBody::Narration(_)))
                .collect::<Vec<_>>()
        })
        .await
        .unwrap();
    let cancelled = kinds.len() - 1;
    assert!(kinds[1..cancelled].iter().all(|n| *n));
    assert!(cancelled > 1, "취소 전에 지나온 길의 서술이 남아야 한다");
}

#[tokio::test]
async fn a_place_beside_the_road_is_named_once_and_the_origin_is_not() {
    use living_world_domain::map::{Location, LocationKind, MapPoint};
    let mut state = calm_world(3);
    state.map.locations.push(Location {
        id: LocationId::new("waystone"),
        name: "이정표 바위".to_owned(),
        region: state.map.locations[1].region.clone(),
        kind: LocationKind::Wilderness,
        danger: 0,
        encounter_table: None,
        point: MapPoint { x: 31.0, y: 65.0 },
    });
    let f = fixture_with(state, 6.0);
    let lines = walk(&f, 6.0, false).await;
    let passed: Vec<_> = lines
        .iter()
        .filter(|l| l.trigger == NarrationTrigger::LandmarkPassed)
        .collect();
    assert_eq!(passed.len(), 1, "{lines:#?}");
    assert_eq!(passed[0].location_id, Some(LocationId::new("waystone")));
    assert!(passed[0].text.contains("이정표 바위"));
    // 출발지(성문)와 도착지(북쪽 숲)는 장소 서술에 나오지 않는다.
    assert!(lines.iter().all(|l| !l.text.contains("아르덴 성문")));
}

#[tokio::test]
async fn nightfall_is_spoken_once_a_day() {
    // 18:30 출발: 20시에 밤이 된다. 그날 같은 시간대 문장은 다시 나오지 않는다.
    let time = Arc::new(ManualTime::new());
    let start = GameTime(START + 9 * 3_600 + 1_800);
    let clock = Arc::new(ScaledClock::new(time.clone(), start, 6.0));
    let f = Fixture {
        store: WorldStore::spawn(calm_world(5)),
        clock,
        time,
    };
    let first = walk(&f, 6.0, false).await;
    let nights: Vec<_> = first
        .iter()
        .filter(|l| l.trigger == NarrationTrigger::TimeOfDay)
        .collect();
    assert_eq!(nights.len(), 1, "{first:#?}");
    let id = |l: &Narration| l.text.clone();
    assert!(
        ["어둠", "해가 완전히", "밤이 깊어"]
            .iter()
            .any(|key| id(nights[0]).contains(key))
    );
    // 숲에서 되돌아 걷는다: 같은 날의 밤 문장은 반복되지 않는다.
    let version = f.version().await.0;
    f.act(go("gate", version, "back")).await.unwrap_or(());
    f.time.advance_seconds(3_000);
    f.settle().await;
    let all = lines(&f).await;
    assert_eq!(
        all.iter()
            .filter(|l| l.trigger == NarrationTrigger::TimeOfDay)
            .count(),
        1
    );
}
