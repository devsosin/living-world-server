use super::*;

#[test]
fn reads_bind_address() {
    let config = Config::from_lookup(|_| Some("127.0.0.1:8080".into())).unwrap();
    assert_eq!(config.bind_addr.port(), 8080);
}

#[test]
fn missing_key_fails_fast() {
    let error = Config::from_lookup(|_| None).unwrap_err();
    assert_eq!(error, ConfigError::Missing("WORLD_ENGINE_ADDR"));
}

#[test]
fn bad_address_is_rejected() {
    let error = Config::from_lookup(|_| Some("nope".into())).unwrap_err();
    assert!(matches!(error, ConfigError::Invalid { .. }));
}
