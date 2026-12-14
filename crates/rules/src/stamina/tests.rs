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
