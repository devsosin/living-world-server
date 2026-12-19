use super::*;

#[test]
fn issued_account_stores_only_hashes_and_the_code_roundtrips() {
    let issued = issue_account(1_000, 500).unwrap();
    let code = issued.recovery_code.expose();
    assert_eq!(code.len(), 35, "30 글자 + 하이픈 5개: {code}");
    assert!(!issued.stored.recovery_hash.contains(code));
    assert!(issued.stored.recovery_hash.starts_with("$argon2id$"));
    assert_eq!(issued.stored.session.expires_at_ms, 1_500);
    assert_eq!(
        issued.stored.session.token_hash,
        hash_token(issued.session_token.expose())
    );
    let parsed = ParsedCode::parse(code).unwrap();
    assert_eq!(parsed.lookup(), issued.stored.recovery_lookup);
    assert!(parsed.matches(&issued.stored.recovery_hash));
}

#[test]
fn recovery_code_parsing_forgives_typing_but_not_wrong_codes() {
    let issued = issue_account(0, 1).unwrap();
    let code = issued.recovery_code.expose();
    let sloppy = format!(" {} ", code.to_lowercase().replace('-', " "));
    let parsed = ParsedCode::parse(&sloppy).unwrap();
    assert!(parsed.matches(&issued.stored.recovery_hash));

    let mut wrong = code.to_owned();
    let last = wrong.pop().unwrap();
    wrong.push(if last == '2' { '3' } else { '2' });
    assert!(
        !ParsedCode::parse(&wrong)
            .unwrap()
            .matches(&issued.stored.recovery_hash)
    );
    assert!(ParsedCode::parse("too-short").is_none());
    assert!(
        ParsedCode::parse(&"U".repeat(30)).is_none(),
        "U 는 알파벳에 없다"
    );
    assert!(!ParsedCode::parse(code).unwrap().matches("not a phc string"));
}

#[test]
fn tokens_and_codes_are_unique_and_hashing_is_stable() {
    let a = issue_session(0, 1).unwrap();
    let b = issue_session(0, 1).unwrap();
    assert_ne!(a.token, b.token);
    assert_eq!(a.token.expose().len(), 64);
    assert_eq!(hash_token(a.token.expose()), a.stored.token_hash);
    assert_ne!(hash_token("a"), hash_token("b"));
}
