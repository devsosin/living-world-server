#![allow(clippy::unwrap_used)]
use serde_json::json;

use super::*;

#[test]
fn channels_use_snake_case_names() {
    for (channel, name) in [
        (ChatChannel::WorldNews, "world_news"),
        (ChatChannel::Region, "region"),
        (ChatChannel::Party, "party"),
        (ChatChannel::System, "system"),
    ] {
        assert_eq!(serde_json::to_value(channel).unwrap(), json!(name));
        assert_eq!(channel.as_str(), name);
    }
}

#[test]
fn only_region_and_party_are_writable() {
    assert!(ChatChannel::Region.writable());
    assert!(ChatChannel::Party.writable());
    assert!(!ChatChannel::WorldNews.writable());
    assert!(!ChatChannel::System.writable());
}

#[test]
fn a_push_is_a_tagged_non_versioned_message() {
    let push = ChatPush::ChatMessage(ChatMessage {
        id: 7,
        channel: ChatChannel::Region,
        sender: Some(ChatSender {
            character_id: 2,
            name: "리나".into(),
        }),
        text: "안녕".into(),
        sent_at_ms: 1_000,
    });
    let value = serde_json::to_value(&push).unwrap();
    assert_eq!(value["kind"], "chat_message");
    assert_eq!(value["payload"]["sender"]["name"], "리나");
    assert!(value.get("seq").is_none());
    assert_eq!(serde_json::from_value::<ChatPush>(value).unwrap(), push);
}
