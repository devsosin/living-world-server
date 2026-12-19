use serde_json::json;

use super::*;

#[test]
fn secrets_are_plain_strings_on_the_wire_but_hidden_in_debug() {
    let grant = SessionGrant {
        account_id: AccountId::new("acc_1"),
        session_token: Secret::new("tok-123".into()),
        expires_at_ms: 9,
    };
    assert_eq!(
        serde_json::to_value(&grant).unwrap(),
        json!({"account_id": "acc_1", "session_token": "tok-123", "expires_at_ms": 9})
    );
    assert!(!format!("{grant:?}").contains("tok-123"));
    let request: RecoverRequest =
        serde_json::from_value(json!({"recovery_code": "ABCDE"})).unwrap();
    assert_eq!(request.recovery_code.expose(), "ABCDE");
}
