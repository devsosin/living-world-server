use living_world_domain::character::Character;
use living_world_domain::ids::{EncounterTableId, RegionId};
use living_world_domain::map::GameMap;
use living_world_domain::time::GameTime;

use crate::movement::*;
use crate::random::{RandomSource, SeededRandom};
use crate::state::Engagement;
use crate::tests::{character_at, line_map, loc};

const T0: GameTime = GameTime(1_000);

struct Fixed(f64);

impl RandomSource for Fixed {
    fn next_unit(&mut self) -> f64 {
        self.0
    }
}

/// a-b 도로를 걸어서 `minutes_to_b` 분이 되게 b 의 좌표를 둔 지도 (4 km/h → 분 ÷ 15 km).
fn map_with(minutes_to_b: u32) -> GameMap {
    let mut map = line_map();
    map.locations[1].point.x = f64::from(minutes_to_b) / 15.0;
    map
}

fn plan_of(minutes_to_b: u32, from: &str, to: &str) -> Travel {
    let map = map_with(minutes_to_b);
    plan_move(&map, &character_at(from), Engagement::Free, &loc(to), T0).unwrap()
}

/// `after` 를 계속 갱신하며 모든 판정 지점의 (경과 분, 조각 초, 마지막 여부) 를 모은다.
fn all_checkpoints(plan: &Travel) -> Vec<(u64, u64, bool)> {
    let mut after = plan.departed_at;
    let mut found = Vec::new();
    while let Some(cp) = next_checkpoint(plan, after) {
        found.push((cp.elapsed_seconds / 60, cp.piece_seconds, cp.is_final));
        after = cp.at;
    }
    found
}

#[test]
fn thirty_minute_move_checks_at_10_20_and_arrival() {
    let plan = plan_of(30, "a", "b");
    assert_eq!(
        all_checkpoints(&plan),
        [(10, 600, false), (20, 600, false), (30, 600, true)]
    );
}

#[test]
fn partial_last_piece_is_checked_once_at_arrival() {
    let plan = plan_of(25, "a", "b");
    assert_eq!(
        all_checkpoints(&plan),
        [(10, 600, false), (20, 600, false), (25, 300, true)]
    );
}

#[test]
fn short_move_still_has_one_proportional_check() {
    let plan = plan_of(4, "a", "b");
    assert_eq!(all_checkpoints(&plan), [(4, 240, true)]);
}

#[test]
fn no_checkpoint_after_arrival_and_none_repeats() {
    let plan = plan_of(30, "a", "b");
    assert_eq!(next_checkpoint(&plan, plan.arrives_at()), None);
    let first = next_checkpoint(&plan, plan.departed_at).unwrap();
    assert_eq!(first.at, GameTime(T0.0 + 600));
    assert_eq!(
        next_checkpoint(&plan, first.at).unwrap().elapsed_seconds,
        1_200
    );
    // 판정 시각 한가운데에서 물어도 그 다음 판정을 준다.
    assert_eq!(
        next_checkpoint(&plan, GameTime(T0.0 + 601))
            .unwrap()
            .elapsed_seconds,
        1_200
    );
}

#[test]
fn encounter_uses_route_danger_per_full_interval() {
    let map = map_with(30);
    let plan = plan_of(30, "a", "b"); // 도로 위 판정 지점: 경로 위험도 3 → 30%
    let cp = next_checkpoint(&plan, T0).unwrap();
    assert!(roll_encounter(&map, &plan, &cp, &mut Fixed(0.29)).is_some());
    assert!(roll_encounter(&map, &plan, &cp, &mut Fixed(0.30)).is_none());
}

#[test]
fn region_bonus_raises_the_encounter_rate_up_to_the_cap() {
    let map = map_with(30);
    let plan = plan_of(30, "a", "b"); // 경로 위험도 3 → 30%
    let cp = next_checkpoint(&plan, T0).unwrap();
    let point = plan.path.sample_at(cp.elapsed_seconds).point;
    let region = map.region_at(point).unwrap().id.clone();
    let bonus = |bonus| {
        [DangerBonus {
            region: region.clone(),
            bonus,
        }]
    };
    // 가산 1 → 위험도 4 → 40%: 0.30~0.39 도 조우, 가산 없을 때는 아니다.
    assert!(roll_encounter_with(&map, &plan, &cp, &bonus(1), &mut Fixed(0.39)).is_some());
    assert!(roll_encounter_with(&map, &plan, &cp, &bonus(1), &mut Fixed(0.40)).is_none());
    assert!(roll_encounter_with(&map, &plan, &cp, &[], &mut Fixed(0.35)).is_none());
    // 큰 가산도 위험도 상한 5 → 50% 에서 멈춘다.
    assert!(roll_encounter_with(&map, &plan, &cp, &bonus(9), &mut Fixed(0.49)).is_some());
    assert!(roll_encounter_with(&map, &plan, &cp, &bonus(9), &mut Fixed(0.50)).is_none());
    // 다른 지역의 가산은 영향이 없다.
    let other = [DangerBonus {
        region: RegionId::new("elsewhere"),
        bonus: 2,
    }];
    assert!(roll_encounter_with(&map, &plan, &cp, &other, &mut Fixed(0.30)).is_none());
}

#[test]
fn region_bonus_adds_event_risk_and_instability() {
    assert_eq!(region_bonus(0, 55), 0);
    assert_eq!(region_bonus(2, 55), 2);
    assert_eq!(
        region_bonus(0, UNSTABLE_STABILITY - 1),
        UNSTABLE_DANGER_BONUS
    );
    assert_eq!(region_bonus(0, UNSTABLE_STABILITY), 0);
    assert_eq!(effective_danger(4, 3), MAX_DANGER);
}

#[test]
fn partial_piece_scales_the_chance_by_length() {
    let map = map_with(5);
    let plan = plan_of(5, "a", "b"); // 30% × 5/10 = 15%
    let cp = next_checkpoint(&plan, T0).unwrap();
    assert!(roll_encounter(&map, &plan, &cp, &mut Fixed(0.149)).is_some());
    assert!(roll_encounter(&map, &plan, &cp, &mut Fixed(0.15)).is_none());
}

#[test]
fn same_seed_gives_same_outcomes() {
    let map = map_with(30);
    let plan = plan_of(30, "a", "b");
    let cp = next_checkpoint(&plan, T0).unwrap();
    let run = |seed| {
        let mut rng = SeededRandom::new(seed);
        (0..32)
            .map(|_| roll_encounter(&map, &plan, &cp, &mut rng))
            .collect::<Vec<_>>()
    };
    assert_eq!(run(7), run(7));
    let hits = run(7).into_iter().flatten().count();
    assert!(hits > 0 && hits < 32, "30% 는 적중과 빗나감이 섞인다");
    assert!(
        run(7)
            .into_iter()
            .flatten()
            .all(|t| t == EncounterTableId::new("woods"))
    );
}

#[test]
fn no_encounter_table_means_no_encounter_and_no_roll() {
    let mut map = map_with(30);
    map.locations[1].encounter_table = None;
    let plan = plan_of(30, "b", "a");
    let cp = next_checkpoint(&plan, T0).unwrap();
    let mut rng = SeededRandom::new(1);
    assert_eq!(roll_encounter(&map, &plan, &cp, &mut rng), None);
    let mut untouched = SeededRandom::new(1);
    assert_eq!(rng.next_unit(), untouched.next_unit());
}

#[test]
fn encounter_stop_matches_a_cancel_at_the_checkpoint() {
    let plan = plan_of(30, "a", "b");
    let cp = next_checkpoint(&plan, T0).unwrap();
    let stop = cancel(&plan, cp.at).unwrap();
    assert_eq!(stop.elapsed_seconds, 600);
    assert!((stop.fraction - 1.0 / 3.0).abs() < 1e-9);
}

#[test]
fn resumed_move_does_not_reroll_the_checkpoint_it_stopped_on() {
    let plan = plan_of(30, "a", "b");
    let stop = cancel(&plan, GameTime(T0.0 + 600)).unwrap().position;
    let now = GameTime(5_000);
    let map = map_with(30);
    let character = Character {
        position: stop,
        ..character_at("a")
    };
    let resumed = plan_move(&map, &character, Engagement::Free, &loc("b"), now).unwrap();
    let cp = next_checkpoint(&resumed, now).unwrap();
    assert_eq!(cp.at, GameTime(now.0 + 600));
}

#[test]
fn cooldown_skips_checks_before_the_end_time_only() {
    let until = cooldown_until(GameTime(1_000));
    assert_eq!(until, GameTime(1_000 + 20 * 60));
    assert!(in_cooldown(Some(until), GameTime(until.0 - 1)));
    assert!(!in_cooldown(Some(until), until));
    assert!(!in_cooldown(None, GameTime(0)));
}

/// 위험도별 기대 조우 횟수 실측: 한 시간(10분 판정 6번) 걷는 동안 1회 이상 조우할 확률이
/// 1 − (1 − 위험도 × 10%)^6 과 같다 (위험도 3 → 약 88%).
#[test]
fn encounter_rate_per_hour_matches_the_design_formula() {
    const TRIALS: u32 = 20_000;
    let map = map_with(30);
    let plan = plan_of(30, "a", "b"); // 판정 지점 위험도 3
    let cp = next_checkpoint(&plan, T0).unwrap();
    let mut rng = SeededRandom::new(2026);
    let mut with_encounter = 0;
    for _ in 0..TRIALS {
        if (0..6).any(|_| roll_encounter(&map, &plan, &cp, &mut rng).is_some()) {
            with_encounter += 1;
        }
    }
    let measured = f64::from(with_encounter) / f64::from(TRIALS);
    let expected = 1.0 - 0.7_f64.powi(6);
    assert!(
        (measured - expected).abs() < 0.01,
        "{measured} vs {expected}"
    );
}
