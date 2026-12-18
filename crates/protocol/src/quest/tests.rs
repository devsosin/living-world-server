use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use super::*;
use crate::event::{EventKind, WorldEvent};
use crate::job::Command;

fn roundtrip<T: Serialize + DeserializeOwned>(raw: &str) -> T {
    let value: Value = serde_json::from_str(raw).unwrap();
    let parsed: T = serde_json::from_value(value.clone()).unwrap();
    assert_eq!(serde_json::to_value(&parsed).unwrap(), value);
    parsed
}

#[test]
fn quest_events_roundtrip_with_their_kinds() {
    for (raw, kind) in [
        (
            include_str!("../../fixtures/quest/event_quest_accepted.json"),
            EventKind::QuestAccepted,
        ),
        (
            include_str!("../../fixtures/quest/event_quest_progressed.json"),
            EventKind::QuestProgressed,
        ),
        (
            include_str!("../../fixtures/quest/event_quest_completed.json"),
            EventKind::QuestCompleted,
        ),
    ] {
        let event: WorldEvent = roundtrip(raw);
        assert_eq!(event.body.kind(), kind);
    }
}

#[test]
fn the_snapshot_quests_and_the_offer_command_roundtrip() {
    let quests: Vec<QuestView> =
        roundtrip(include_str!("../../fixtures/quest/snapshot_quests.json"));
    assert_eq!((quests[0].progress, quests[0].goal), (1, 3));
    assert!(!quests[0].repeatable && quests[0].daily_limit.is_none());
    assert_eq!(
        (
            quests[1].repeatable,
            quests[1].daily_limit,
            quests[1].done_today
        ),
        (true, Some(3), Some(2))
    );
    let command: Command = roundtrip(include_str!(
        "../../fixtures/quest/command_quest_offer.json"
    ));
    assert_eq!(command.kind(), "quest_offer");
}

#[test]
fn a_reward_field_on_the_offer_command_is_ignored_and_never_echoed() {
    // 보상·목표는 명령에 실리지 않는다: 알 수 없는 필드는 읽어도 버려지고 서버 표만 쓴다.
    let value = serde_json::json!({
        "npc_id": "gate_innkeeper", "template_id": "errand_post", "text": "x", "reward_gold": 9999
    });
    let parsed: QuestOfferProposal = serde_json::from_value(value).unwrap();
    assert_eq!(parsed.template_id, "errand_post");
    assert!(
        serde_json::to_value(&parsed)
            .unwrap()
            .get("reward_gold")
            .is_none()
    );
}
