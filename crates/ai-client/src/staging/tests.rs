use living_world_protocol::RejectReason;

use super::*;

const TEMPLATE: &str = "붉은엄니 부족이 3일째 국경에 모여 있다.";

#[test]
fn a_rewording_that_keeps_the_facts_is_accepted() {
    let raw = r#"{"text": "국경에는 붉은엄니 부족이 3일째 모여 있어 긴장이 감돈다."}"#;
    assert_eq!(
        parse_staging(TEMPLATE, raw).unwrap(),
        "국경에는 붉은엄니 부족이 3일째 모여 있어 긴장이 감돈다."
    );
}

#[test]
fn invented_numbers_empty_or_long_text_and_bad_shapes_are_rejected() {
    for raw in [
        r#"{"text": "병사 500명이 모였다."}"#,
        r#"{"text": "  "}"#,
        r#"{"text": "모였다.", "extra": 1}"#,
        "{ 깨진 JSON",
        r#"{"other": "x"}"#,
    ] {
        assert_eq!(
            parse_staging(TEMPLATE, raw),
            Err(RejectReason::SchemaInvalid),
            "{raw}"
        );
    }
    let long = "가".repeat(MAX_STAGING_CHARS + 1);
    assert!(check_staging(TEMPLATE, &long).is_err());
    assert!(check_staging(TEMPLATE, &"가".repeat(MAX_STAGING_CHARS)).is_ok());
}

#[test]
fn the_request_carries_only_the_kind_and_the_template_and_a_versioned_prompt() {
    let request = staging_request(&StagingBrief {
        kind: "world_event_started".into(),
        text: TEMPLATE.into(),
    });
    assert_eq!(request.prompt_version.as_deref(), Some(PROMPT_STAGING));
    let user = &request.messages.last().unwrap().content;
    assert!(user.contains(TEMPLATE) && user.contains("world_event_started"));
}
