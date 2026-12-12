use super::*;

#[test]
fn resume_message_is_parsed() {
    let message = ClientMessage::parse(r#"{"type":"resume","resume_from":7}"#);
    assert_eq!(
        message,
        Some(ClientMessage::Resume {
            resume_from: EventSeq(7)
        })
    );
}

#[test]
fn unknown_messages_are_ignored() {
    assert_eq!(ClientMessage::parse("hello"), None);
    assert_eq!(ClientMessage::parse(r#"{"type":"resume"}"#), None);
    assert_eq!(ClientMessage::parse(r#"{"type":"dance"}"#), None);
}
