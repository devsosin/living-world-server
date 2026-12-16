use living_world_protocol::AiMode;

use super::*;

fn lookup(pairs: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<String> {
    move |key| {
        pairs
            .iter()
            .find(|(name, _)| *name == key)
            .map(|(_, value)| (*value).to_owned())
    }
}

#[test]
fn off_needs_no_database() {
    let config = Config::from_lookup(lookup(&[])).unwrap();
    assert_eq!(config.ai.mode, AiMode::Off);
    assert_eq!(config.world_id, "dev");
    assert_eq!(config.database_url, None);
}

#[test]
fn mock_needs_a_database_to_submit_to() {
    let error = Config::from_lookup(lookup(&[("AI_MODE", "mock")])).unwrap_err();
    assert_eq!(error, ConfigError::Missing("DATABASE_URL"));
    let ok = Config::from_lookup(lookup(&[
        ("AI_MODE", "mock"),
        ("DATABASE_URL", "postgres://x"),
    ]))
    .unwrap();
    assert_eq!(ok.ai.mode, AiMode::Mock);
}

#[test]
fn a_bad_mode_fails_fast() {
    let error = Config::from_lookup(lookup(&[("AI_MODE", "turbo")])).unwrap_err();
    assert!(matches!(error, ConfigError::Ai(_)));
}
