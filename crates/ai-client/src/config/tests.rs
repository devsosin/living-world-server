use std::collections::HashMap;

use living_world_protocol::{AiLayer, AiMode};

use super::*;

fn lookup(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
    let map: HashMap<String, String> = pairs
        .iter()
        .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
        .collect();
    move |key| map.get(key).cloned()
}

#[test]
fn default_is_off() {
    let config = AiConfig::from_lookup(lookup(&[])).unwrap();
    assert_eq!(config.mode, AiMode::Off);
    assert_eq!(config.downgraded_from, None);
}

#[test]
fn reads_every_mode_without_a_key_when_no_call_is_made() {
    for (raw, mode) in [
        ("off", AiMode::Off),
        ("MOCK", AiMode::Mock),
        ("replay", AiMode::Replay),
    ] {
        let config = AiConfig::from_lookup(lookup(&[("AI_MODE", raw)])).unwrap();
        assert_eq!(config.mode, mode);
        assert_eq!(config.downgraded_from, None);
    }
}

#[test]
fn live_and_record_without_key_fall_back_to_off() {
    for (raw, requested) in [("live", AiMode::Live), ("record", AiMode::Record)] {
        let config = AiConfig::from_lookup(lookup(&[("AI_MODE", raw)])).unwrap();
        assert_eq!(config.mode, AiMode::Off);
        assert_eq!(config.downgraded_from, Some(requested));
    }
    let blank =
        AiConfig::from_lookup(lookup(&[("AI_MODE", "live"), ("ANTHROPIC_API_KEY", " ")])).unwrap();
    assert_eq!(blank.mode, AiMode::Off);
}

#[test]
fn live_with_any_provider_key_stays_live() {
    for name in PROVIDER_KEY_NAMES {
        let config = AiConfig::from_lookup(lookup(&[("AI_MODE", "live"), (name, "x")])).unwrap();
        assert_eq!(config.mode, AiMode::Live);
        assert_eq!(config.downgraded_from, None);
    }
}

#[test]
fn bad_mode_or_budget_fails_fast() {
    let mode = AiConfig::from_lookup(lookup(&[("AI_MODE", "turbo")])).unwrap_err();
    assert_eq!(mode, AiConfigError::InvalidMode("turbo".into()));
    let budget = AiConfig::from_lookup(lookup(&[("AI_TOKEN_BUDGET", "많이")])).unwrap_err();
    assert!(matches!(budget, AiConfigError::InvalidBudget(_)));
}

#[test]
fn error_text_never_contains_a_key_value() {
    let error = AiConfig::from_lookup(lookup(&[("AI_MODE", "x"), ("OPENAI_API_KEY", "sk-secret")]))
        .unwrap_err();
    assert!(!error.to_string().contains("sk-secret"));
}

#[test]
fn layer_limits_split_the_budget_10_20_70() {
    let config = AiConfig::from_lookup(lookup(&[("AI_TOKEN_BUDGET", "1000")])).unwrap();
    assert_eq!(config.budget.layer_limit(AiLayer::World), 100);
    assert_eq!(config.budget.layer_limit(AiLayer::Chief), 200);
    assert_eq!(config.budget.layer_limit(AiLayer::Individual), 700);
}

#[test]
fn timeouts_and_intervals_follow_the_design_defaults() {
    let config = AiConfig::default();
    assert_eq!(config.timeout(AiLayer::Chief).as_secs(), 20);
    assert_eq!(config.timeout(AiLayer::Individual).as_secs(), 8);
    assert_eq!(config.min_interval(AiLayer::World).as_secs(), 300);
    assert_eq!(config.min_interval(AiLayer::Chief).as_secs(), 60);
}
