use living_world_domain::character::Stamina;

use super::*;
use crate::stamina::FULL_RUN_DRAIN_PERCENT;

fn stamina(current: u32) -> Stamina {
    Stamina { current, max: 100 }
}

#[test]
fn running_drains_and_resting_recovers_per_minute() {
    assert_eq!(stamina_after(stamina(100), Pace::Run, 600).current, 80);
    assert_eq!(stamina_after(stamina(50), Pace::Walk, 600).current, 60);
    assert_eq!(stamina_after(stamina(50), Pace::Idle, 600).current, 80);
}

#[test]
fn results_are_clamped_to_zero_and_max() {
    assert_eq!(stamina_after(stamina(5), Pace::Run, 36_000).current, 0);
    assert_eq!(stamina_after(stamina(95), Pace::Idle, 36_000).current, 100);
}

#[test]
fn run_time_until_empty_matches_the_drain() {
    let seconds = run_seconds_until_empty(stamina(100));
    assert_eq!(seconds, 3_000);
    assert!(stamina_after(stamina(100), Pace::Run, seconds).is_empty());
    assert!(!stamina_after(stamina(100), Pace::Run, seconds - 60).is_empty());
    assert_eq!(run_seconds_until_empty(stamina(0)), 0);
    // 올림: 1 이 남아도 30초 안에는 0 이 되지 않고 30초에 0 이 된다.
    let one = run_seconds_until_empty(stamina(1));
    assert!(stamina_after(stamina(1), Pace::Run, one).is_empty());
}

#[test]
fn toggling_every_few_seconds_costs_the_same_as_running_the_whole_time() {
    // 20초 달리고 20초 걷기를 반복해도 달린 시간만큼 줄어든다 (활동마다 소수를 버리면 비용이 0 이 된다).
    let spans: Vec<_> = (0..90)
        .flat_map(|_| [(Pace::Run, 20), (Pace::Walk, 20)])
        .collect();
    let toggled = stamina_over(stamina(100), spans, FULL_RUN_DRAIN_PERCENT);
    // 달린 1800초 = 분당 2 × 30분 = 60 감소, 걸은 1800초 = 분당 1 × 30분 = 30 회복.
    assert_eq!(toggled.current, 70);
    assert_eq!(
        stamina_over(stamina(100), [(Pace::Run, 600)], FULL_RUN_DRAIN_PERCENT).current,
        stamina_after(stamina(100), Pace::Run, 600).current
    );
}

#[test]
fn a_reduced_run_drain_costs_proportionally_less_and_lasts_longer() {
    // 걷기 5단계 −16%: 600초(10분) 달리기는 20 이 아니라 16.8 → 100 − 16.8 = 83.2, 내림 83.
    assert_eq!(
        stamina_over(stamina(100), [(Pace::Run, 600)], 84).current,
        83
    );
    let units = stamina_units_over(stamina(100), [], 84);
    assert_eq!(run_seconds_until_units_empty(units, 100), 3_000);
    assert!(
        run_seconds_until_units_empty(units, 84) > 3_500,
        "50분보다 길게 달린다"
    );
    // 소모 배율이 0 이어도 나누지 않는다.
    assert!(run_seconds_until_units_empty(units, 0) > 0);
}

mod effects {
    use living_world_domain::character::Character;
    use living_world_domain::world::static_world;

    use crate::passive::passive_effects;
    use crate::stamina::{FULL_RUN_DRAIN_PERCENT, run_drain_percent, stamina_max_of};

    fn hero() -> Character {
        static_world().unwrap().character
    }

    #[test]
    fn max_is_the_vitality_formula_plus_the_walking_bonus() {
        let mut character = hero();
        let vitality = character.stat_totals(character.level).vitality;
        let base = 60 + 5 * vitality;
        assert_eq!(stamina_max_of(&character), base);
        assert_eq!(run_drain_percent(&character), FULL_RUN_DRAIN_PERCENT);
        character.allocated.vitality += 4;
        assert_eq!(stamina_max_of(&character), base + 20);
    }

    #[test]
    fn walking_training_raises_max_and_cuts_run_drain() {
        let mut character = hero();
        let plain = stamina_max_of(&character);
        character.passives.walking_seconds = 9_000 * 60;
        let effects = passive_effects(&character, None);
        assert_eq!(effects.stamina_max_flat, 16);
        assert_eq!(stamina_max_of(&character), plain + 16);
        assert_eq!(run_drain_percent(&character), 84);
    }
}
