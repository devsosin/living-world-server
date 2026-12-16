use std::time::Duration;

use super::*;

fn lookup(tick: Option<&'static str>) -> impl Fn(&str) -> Option<String> {
    move |key| match key {
        "DATABASE_URL" => Some("postgres://u:secret@db/x".into()),
        "SCHEDULER_TICK_MS" => tick.map(Into::into),
        _ => None,
    }
}

#[test]
fn defaults_to_dev_world_and_one_second() {
    let config = Config::from_lookup(lookup(None)).unwrap();
    assert_eq!(config.world_id, "dev");
    assert_eq!(config.tick, Duration::from_secs(1));
}

#[test]
fn missing_database_fails_fast_without_echoing_values() {
    let error = Config::from_lookup(|_| None).unwrap_err();
    assert_eq!(error, ConfigError::Missing("DATABASE_URL"));
}

#[test]
fn bad_or_tiny_tick_is_rejected() {
    for value in ["abc", "10", "0"] {
        let error = Config::from_lookup(lookup(Some(value))).unwrap_err();
        assert!(matches!(error, ConfigError::Invalid { .. }), "{value}");
    }
}
