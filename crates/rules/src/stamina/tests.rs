use living_world_domain::character::Stamina;

use super::*;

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
    let toggled = stamina_over(stamina(100), spans);
    // 달린 1800초 = 분당 2 × 30분 = 60 감소, 걸은 1800초 = 분당 1 × 30분 = 30 회복.
    assert_eq!(toggled.current, 70);
    assert_eq!(
        stamina_over(stamina(100), [(Pace::Run, 600)]).current,
        stamina_after(stamina(100), Pace::Run, 600).current
    );
}
