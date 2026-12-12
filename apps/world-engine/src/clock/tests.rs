use std::sync::Arc;

use living_world_domain::time::GameTime;

use super::*;

const START: u64 = 63_189_600;

fn clock(scale: f64) -> (ScaledClock, Arc<ManualTime>) {
    let time = Arc::new(ManualTime::new());
    (ScaledClock::new(time.clone(), GameTime(START), scale), time)
}

#[test]
fn same_real_instant_gives_same_game_time() {
    let (clock, _) = clock(6.0);
    assert_eq!(clock.now().game_time, clock.now().game_time);
    assert_eq!(clock.now().game_time, GameTime(START));
}

#[test]
fn ten_real_seconds_are_one_game_minute_at_default_scale() {
    let (clock, time) = clock(DEFAULT_TIME_SCALE);
    time.advance_seconds(10);
    assert_eq!(clock.now().game_time, GameTime(START + 60));
    time.advance_seconds(300);
    assert_eq!(clock.now().game_time, GameTime(START + 60 + 1800));
}

#[test]
fn scale_multiplier_speeds_game_time_up() {
    let (clock, time) = clock(600.0);
    time.advance_seconds(3);
    assert_eq!(clock.now().game_time, GameTime(START + 1800));
    assert_eq!(clock.now().time_scale, 600.0);
}

#[test]
fn sub_second_real_time_counts() {
    let (clock, time) = clock(6.0);
    time.advance_ms(500);
    assert_eq!(clock.now().game_time, GameTime(START + 3));
}

#[test]
fn paused_clock_does_not_advance_and_resumes_where_it_stopped() {
    let (clock, time) = clock(6.0);
    time.advance_seconds(10);
    clock.pause();
    time.advance_seconds(1_000);
    assert_eq!(clock.now().game_time, GameTime(START + 60));
    clock.pause();
    clock.resume();
    time.advance_seconds(10);
    assert_eq!(clock.now().game_time, GameTime(START + 120));
}

#[test]
fn reading_reports_server_time_from_the_source() {
    let (clock, time) = clock(6.0);
    time.advance_ms(42);
    assert_eq!(clock.now().server_time_ms, 42);
}
