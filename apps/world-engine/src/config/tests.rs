use super::*;
use crate::auth::ClientIpSource;
use crate::world::SignupPolicy;

#[test]
fn reads_bind_address() {
    let config =
        Config::from_lookup(|key| (key == "WORLD_ENGINE_ADDR").then(|| "127.0.0.1:8080".into()))
            .unwrap();
    assert_eq!(config.bind_addr.port(), 8080);
}

#[test]
fn missing_key_fails_fast() {
    let error = Config::from_lookup(|_| None).unwrap_err();
    assert_eq!(error, ConfigError::Missing("WORLD_ENGINE_ADDR"));
}

#[test]
fn bad_address_is_rejected() {
    let error =
        Config::from_lookup(|key| (key == "WORLD_ENGINE_ADDR").then(|| "nope".into())).unwrap_err();
    assert!(matches!(error, ConfigError::Invalid { .. }));
}

fn lookup_with(scale: Option<&'static str>) -> impl Fn(&str) -> Option<String> {
    move |key| match key {
        "WORLD_ENGINE_ADDR" => Some("127.0.0.1:8080".into()),
        "WORLD_ENGINE_TIME_SCALE" => scale.map(Into::into),
        _ => None,
    }
}

#[test]
fn time_scale_defaults_to_six() {
    assert_eq!(
        Config::from_lookup(lookup_with(None)).unwrap().time_scale,
        6.0
    );
}

#[test]
fn time_scale_can_be_raised_by_env() {
    let config = Config::from_lookup(lookup_with(Some("600"))).unwrap();
    assert_eq!(config.time_scale, 600.0);
}

#[test]
fn bad_time_scale_is_rejected() {
    for value in ["0", "-3", "fast", "inf", "NaN"] {
        let error = Config::from_lookup(lookup_with(Some(value))).unwrap_err();
        assert!(matches!(error, ConfigError::Invalid { .. }), "{value}");
    }
}

fn lookup_with_seed(seed: &'static str) -> impl Fn(&str) -> Option<String> {
    move |key| match key {
        "WORLD_ENGINE_ADDR" => Some("127.0.0.1:8080".into()),
        "WORLD_ENGINE_SEED" => Some(seed.into()),
        _ => None,
    }
}

#[test]
fn seed_is_optional_and_fixed_by_env() {
    assert_eq!(Config::from_lookup(lookup_with(None)).unwrap().seed, None);
    let config = Config::from_lookup(lookup_with_seed("42")).unwrap();
    assert_eq!(config.seed, Some(42));
}

#[test]
fn bad_seed_is_rejected() {
    for value in ["-1", "seed", "1.5", ""] {
        let error = Config::from_lookup(lookup_with_seed(value)).unwrap_err();
        assert!(matches!(error, ConfigError::Invalid { .. }), "{value}");
    }
}

fn lookup_with_url(url: Option<&'static str>) -> impl Fn(&str) -> Option<String> {
    move |key| match key {
        "WORLD_ENGINE_ADDR" => Some("127.0.0.1:8080".into()),
        "DATABASE_URL" => url.map(Into::into),
        _ => None,
    }
}

#[test]
fn database_url_is_optional_and_blank_means_memory_mode() {
    let none = Config::from_lookup(lookup_with_url(None)).unwrap();
    let blank = Config::from_lookup(lookup_with_url(Some("  "))).unwrap();
    let set = Config::from_lookup(lookup_with_url(Some("postgres://u@h/db"))).unwrap();
    assert_eq!(none.database_url, None);
    assert_eq!(blank.database_url, None);
    assert_eq!(set.database_url.as_deref(), Some("postgres://u@h/db"));
}

#[test]
fn source_commit_is_optional_and_blank_means_none() {
    let with = |value: &'static str| {
        Config::from_lookup(move |key| match key {
            "WORLD_ENGINE_ADDR" => Some("127.0.0.1:8080".into()),
            "WORLD_ENGINE_SOURCE_COMMIT" => Some(value.into()),
            _ => None,
        })
        .unwrap()
        .source_commit
    };
    assert_eq!(with("abc123"), Some("abc123".into()));
    assert_eq!(with("  "), None);
    assert_eq!(
        Config::from_lookup(lookup_with(None))
            .unwrap()
            .source_commit,
        None
    );
}

#[test]
fn scheduler_mode_defaults_to_inprocess_and_external_needs_a_database() {
    let with = |mode: Option<&'static str>, database: bool| {
        Config::from_lookup(move |key| match key {
            "WORLD_ENGINE_ADDR" => Some("127.0.0.1:8080".into()),
            "SCHEDULER_MODE" => mode.map(Into::into),
            "DATABASE_URL" => database.then(|| "postgres://x".into()),
            _ => None,
        })
    };
    assert_eq!(
        with(None, false).unwrap().scheduler,
        SchedulerMode::InProcess
    );
    assert_eq!(
        with(Some("external"), true).unwrap().scheduler,
        SchedulerMode::External
    );
    assert!(matches!(
        with(Some("external"), false),
        Err(ConfigError::Invalid { .. })
    ));
    assert!(matches!(
        with(Some("cloud"), true),
        Err(ConfigError::Invalid { .. })
    ));
}

#[test]
fn ai_mode_defaults_to_off_and_bad_value_fails_fast() {
    let config = Config::from_lookup(lookup_with(None)).unwrap();
    assert_eq!(config.ai.mode, living_world_protocol::AiMode::Off);
    let error = Config::from_lookup(|key| match key {
        "WORLD_ENGINE_ADDR" => Some("127.0.0.1:8080".into()),
        "AI_MODE" => Some("turbo".into()),
        _ => None,
    })
    .unwrap_err();
    assert!(matches!(error, ConfigError::Ai(_)));
}

#[test]
fn ai_chief_is_off_unless_factions_are_listed() {
    let base = |key: &str| (key == "WORLD_ENGINE_ADDR").then(|| "127.0.0.1:0".to_owned());
    assert!(Config::from_lookup(base).unwrap().ai_chief.is_empty());
    let listed = |key: &str| match key {
        "WORLD_ENGINE_ADDR" => Some("127.0.0.1:0".to_owned()),
        "AI_CHIEF_FACTIONS" => Some("redfang_orcs".to_owned()),
        _ => None,
    };
    assert_eq!(
        Config::from_lookup(listed).unwrap().ai_chief,
        ["redfang_orcs"]
    );
}

fn token_lookup(
    current: Option<&'static str>,
    legacy: Option<&'static str>,
) -> impl Fn(&str) -> Option<String> {
    move |key| match key {
        "WORLD_ENGINE_ADDR" => Some("127.0.0.1:8080".into()),
        "WORLD_ADMIN_TOKEN" => current.map(Into::into),
        "WORLD_ENGINE_ADMIN_TOKEN" => legacy.map(Into::into),
        _ => None,
    }
}

#[test]
fn admin_token_prefers_the_new_name_and_falls_back_to_the_old_one() {
    let token = |current, legacy| {
        Config::from_lookup(token_lookup(current, legacy))
            .unwrap()
            .admin_token
    };
    assert_eq!(token(Some("new"), Some("old")).as_deref(), Some("new"));
    assert_eq!(token(None, Some("old")).as_deref(), Some("old"));
    assert_eq!(token(Some("new"), None).as_deref(), Some("new"));
    assert_eq!(token(Some(" "), Some("old")).as_deref(), Some("old"));
    assert_eq!(token(None, None), None);
}

fn lookup_signup(
    max: Option<&'static str>,
    open: Option<&'static str>,
) -> impl Fn(&str) -> Option<String> {
    move |key| match key {
        "WORLD_ENGINE_ADDR" => Some("127.0.0.1:8080".into()),
        "WORLD_MAX_PLAYERS" => max.map(Into::into),
        "WORLD_SIGNUP_OPEN" => open.map(Into::into),
        _ => None,
    }
}

#[test]
fn signup_defaults_to_open_with_fifty_seats() {
    let config = Config::from_lookup(lookup_signup(None, None)).unwrap();
    assert_eq!(config.signup, SignupPolicy::default());
    assert_eq!((config.signup.open, config.signup.max_players), (true, 50));
}

#[test]
fn signup_reads_capacity_and_switch() {
    let config = Config::from_lookup(lookup_signup(Some("12"), Some("Off"))).unwrap();
    assert_eq!((config.signup.open, config.signup.max_players), (false, 12));
    let config = Config::from_lookup(lookup_signup(None, Some("1"))).unwrap();
    assert!(config.signup.open);
}

#[test]
fn bad_signup_values_are_rejected() {
    for max in ["0", "-1", "many", ""] {
        let error = Config::from_lookup(lookup_signup(Some(max), None)).unwrap_err();
        assert!(
            matches!(
                error,
                ConfigError::Invalid {
                    key: "WORLD_MAX_PLAYERS",
                    ..
                }
            ),
            "{max}"
        );
    }
    let error = Config::from_lookup(lookup_signup(None, Some("maybe"))).unwrap_err();
    assert!(matches!(
        error,
        ConfigError::Invalid {
            key: "WORLD_SIGNUP_OPEN",
            ..
        }
    ));
}

fn lookup_forwarded(value: Option<&'static str>) -> impl Fn(&str) -> Option<String> {
    move |key| match key {
        "WORLD_ENGINE_ADDR" => Some("127.0.0.1:8080".into()),
        "WORLD_TRUST_FORWARDED_FOR" => value.map(Into::into),
        _ => None,
    }
}

#[test]
fn client_address_comes_from_the_peer_unless_the_proxy_header_is_trusted() {
    let source = |value| {
        Config::from_lookup(lookup_forwarded(value))
            .unwrap()
            .client_ip
    };
    assert_eq!(source(None), ClientIpSource::Peer);
    assert_eq!(source(Some("false")), ClientIpSource::Peer);
    assert_eq!(source(Some("On")), ClientIpSource::ForwardedFor);
    let error = Config::from_lookup(lookup_forwarded(Some("sure"))).unwrap_err();
    assert!(matches!(
        error,
        ConfigError::Invalid {
            key: "WORLD_TRUST_FORWARDED_FOR",
            ..
        }
    ));
}
