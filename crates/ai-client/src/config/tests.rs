use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use living_world_protocol::{AiLayer, AiMode};

use super::*;

fn lookup(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
    let map: HashMap<String, String> = pairs
        .iter()
        .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
        .collect();
    move |key| map.get(key).cloned()
}

fn read(pairs: &[(&str, &str)]) -> AiConfig {
    AiConfig::from_lookup(lookup(pairs)).unwrap()
}

#[test]
fn default_is_off() {
    let config = read(&[]);
    assert_eq!(config.mode, AiMode::Off);
    assert_eq!(config.downgraded_from, None);
}

#[test]
fn off_and_mock_need_nothing() {
    for (raw, mode) in [("off", AiMode::Off), ("MOCK", AiMode::Mock)] {
        let config = read(&[("AI_MODE", raw)]);
        assert_eq!(config.mode, mode);
        assert_eq!(config.downgraded_from, None);
    }
}

#[test]
fn replay_needs_a_recording_dir_but_no_key() {
    let none = read(&[("AI_MODE", "replay")]);
    assert_eq!(
        (none.mode, none.downgraded_from),
        (AiMode::Off, Some(AiMode::Replay))
    );
    let ok = read(&[("AI_MODE", "replay"), ("LLM_REPLAY_DIR", "/rec")]);
    assert_eq!(ok.mode, AiMode::Replay);
    assert_eq!(ok.replay_dir.as_deref(), Some(Path::new("/rec")));
}

#[test]
fn live_and_record_without_key_fall_back_to_off() {
    for (raw, requested) in [("live", AiMode::Live), ("record", AiMode::Record)] {
        let config = read(&[
            ("AI_MODE", raw),
            ("AI_LLM_CONFIG", "llm.toml"),
            ("LLM_REPLAY_DIR", "/rec"),
        ]);
        assert_eq!(config.mode, AiMode::Off);
        assert_eq!(config.downgraded_from, Some(requested));
    }
    let blank = read(&[
        ("AI_MODE", "live"),
        ("AI_LLM_CONFIG", "llm.toml"),
        ("ANTHROPIC_API_KEY", " "),
    ]);
    assert_eq!(blank.mode, AiMode::Off);
}

#[test]
fn live_needs_a_key_and_a_routing_file() {
    for name in PROVIDER_KEY_NAMES {
        let config = read(&[
            ("AI_MODE", "live"),
            ("AI_LLM_CONFIG", "llm.toml"),
            (name, "x"),
        ]);
        assert_eq!(config.mode, AiMode::Live);
        assert_eq!(config.downgraded_from, None);
    }
    // 라우팅 파일·환경변수가 없어도 키만 있으면 기본 라우팅으로 켜진다.
    let no_file = read(&[("AI_MODE", "live"), ("OPENAI_API_KEY", "x")]);
    assert_eq!(no_file.mode, AiMode::Live);
}

#[test]
fn record_needs_key_and_recording_dir() {
    let all = [
        ("AI_MODE", "record"),
        ("OPENAI_API_KEY", "x"),
        ("AI_LLM_CONFIG", "llm.toml"),
        ("LLM_REPLAY_DIR", "/rec"),
    ];
    assert_eq!(read(&all).mode, AiMode::Record);
    for skip in [1, 3] {
        let partial: Vec<_> = all
            .iter()
            .enumerate()
            .filter(|(index, _)| *index != skip)
            .map(|(_, pair)| *pair)
            .collect();
        assert_eq!(read(&partial).mode, AiMode::Off, "빠진 항목 {skip}");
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
    let config = read(&[("AI_TOKEN_BUDGET", "1000")]);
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

#[test]
fn limits_are_read_from_the_environment() {
    let config = read(&[
        ("AI_BUDGET_SHARES", "5, 25, 70"),
        ("AI_BREAKER_FAILURES", "3"),
        ("AI_BREAKER_OPEN_SECS", "60"),
        ("AI_TIMEOUT_STRATEGIC_SECS", "30"),
        ("AI_TIMEOUT_INDIVIDUAL_SECS", "4"),
        ("AI_INTERVAL_CHIEF_SECS", "10"),
        ("AI_INTERVAL_WORLD_SECS", "20"),
        ("AI_AUTH_COOLDOWN_SECS", "30"),
        ("AI_MAX_CONCURRENT", "2"),
        ("AI_TOKEN_BUDGET", "1000"),
    ]);
    assert_eq!(config.budget.layer_limit(AiLayer::World), 50);
    assert_eq!(config.budget.layer_limit(AiLayer::Chief), 250);
    assert_eq!(config.breaker.max_failures, 3);
    assert_eq!(config.breaker.open_for.as_secs(), 60);
    assert_eq!(config.timeout(AiLayer::World).as_secs(), 30);
    assert_eq!(config.timeout(AiLayer::Individual).as_secs(), 4);
    assert_eq!(config.min_interval(AiLayer::Chief).as_secs(), 10);
    assert_eq!(config.min_interval(AiLayer::World).as_secs(), 20);
    assert_eq!(config.limits.max_concurrent, 2);
    assert_eq!(config.limits.auth_cooldown.as_secs(), 30);
}

#[test]
fn bad_limits_fail_fast_and_defaults_stay_without_them() {
    for pair in [
        ("AI_BUDGET_SHARES", "10,20"),
        ("AI_BUDGET_SHARES", "10,20,700"),
        ("AI_MAX_CONCURRENT", "0"),
        ("AI_BREAKER_FAILURES", "x"),
        ("AI_INTERVAL_WORLD_SECS", "-1"),
    ] {
        let error = AiConfig::from_lookup(lookup(&[pair])).unwrap_err();
        assert!(matches!(error, AiConfigError::InvalidLimit(key, _) if key == pair.0));
    }
    assert_eq!(read(&[]), AiConfig::default());
    assert_eq!(AiConfig::default().limits.max_concurrent, 4);
}

#[test]
fn live_runs_on_environment_routing_alone_but_not_without_a_key() {
    let routed = [
        ("AI_MODE", "live"),
        ("LLM_WORLD_PROVIDER", "anthropic"),
        ("LLM_WORLD_MODEL", "m"),
    ];
    let without_key = read(&routed);
    assert_eq!(
        (without_key.mode, without_key.downgraded_from),
        (AiMode::Off, Some(AiMode::Live))
    );
    let mut with_key = routed.to_vec();
    with_key.push(("ANTHROPIC_API_KEY", "fake-not-a-secret"));
    let config = read(&with_key);
    assert_eq!(config.mode, AiMode::Live);
    assert!(config.env_routing);
}

#[test]
fn the_provider_report_says_only_whether_a_key_is_present() {
    let report = provider_key_report(lookup(&[
        ("OPENAI_API_KEY", "fake-not-a-secret"),
        ("ANTHROPIC_API_KEY", "  "),
    ]));
    let expected: BTreeMap<String, bool> =
        [("openai".to_owned(), true), ("anthropic".to_owned(), false)].into();
    assert_eq!(report, expected);
    assert!(!format!("{report:?}").contains("fake-not-a-secret"));
}

#[test]
fn tiers_default_to_all_and_can_be_narrowed() {
    assert_eq!(read(&[]).tiers.len(), 3);
    let config = read(&[("AI_TIERS", " NPC , chief")]);
    assert!(config.tier_enabled(AiLayer::Individual));
    assert!(config.tier_enabled(AiLayer::Chief));
    assert!(!config.tier_enabled(AiLayer::World));
    let error = AiConfig::from_lookup(lookup(&[("AI_TIERS", "npc,orc")])).unwrap_err();
    assert!(matches!(error, AiConfigError::InvalidLimit("AI_TIERS", _)));
}

#[test]
fn spend_cap_reads_usd_without_floats() {
    assert_eq!(read(&[]).spend_cap_micro_usd, None);
    for (raw, micro) in [("0.30", 300_000), ("2", 2_000_000), ("0.000001", 1)] {
        assert_eq!(
            read(&[("AI_BUDGET_USD", raw)]).spend_cap_micro_usd,
            Some(micro)
        );
    }
    for raw in ["x", "-1", "0.1234567", "1.2.3", ".5"] {
        let error = AiConfig::from_lookup(lookup(&[("AI_BUDGET_USD", raw)])).unwrap_err();
        assert!(matches!(
            error,
            AiConfigError::InvalidLimit("AI_BUDGET_USD", _)
        ));
    }
}
