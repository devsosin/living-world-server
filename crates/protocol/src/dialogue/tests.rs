use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use super::*;
use crate::action::{ActionId, ActionRequest};
use crate::event::{EventBody, EventKind, WorldEvent};

fn roundtrip<T: Serialize + DeserializeOwned>(raw: &str) -> T {
    let value: Value = serde_json::from_str(raw).unwrap();
    let parsed: T = serde_json::from_value(value.clone()).unwrap();
    assert_eq!(serde_json::to_value(&parsed).unwrap(), value);
    parsed
}

#[test]
fn npcs_here_and_class_offers_fixtures_roundtrip() {
    let npcs: Vec<NpcHere> = roundtrip(include_str!("../../fixtures/dialogue/npcs_here.json"));
    assert_eq!(npcs[0].role, NpcRole::ClassInstructor);
    assert!(npcs[0].can_talk);
    let offers: Vec<ClassOffer> =
        roundtrip(include_str!("../../fixtures/dialogue/class_offers.json"));
    assert_eq!(offers[0].source, ClassOfferSource::Npc);
    assert_eq!(offers[1].from_npc_id, None);
}

#[test]
fn dialogue_actions_use_target_id_and_choice_id_only() {
    let talk: ActionRequest =
        roundtrip(include_str!("../../fixtures/dialogue/action_talk_npc.json"));
    assert_eq!(talk.action_id, ActionId::TalkNpc);
    let choose: ActionRequest = roundtrip(include_str!(
        "../../fixtures/dialogue/action_dialogue_choose.json"
    ));
    assert_eq!(choose.action_id, ActionId::DialogueChoose);
    assert_eq!(choose.choice_id.as_deref(), Some("pick_warrior"));
    let end: ActionRequest = roundtrip(include_str!(
        "../../fixtures/dialogue/action_dialogue_end.json"
    ));
    assert_eq!(end.action_id, ActionId::DialogueEnd);
}

#[test]
fn dialogue_and_offer_events_roundtrip_with_their_kinds() {
    for (raw, kind) in [
        (
            include_str!("../../fixtures/dialogue/event_dialogue_line.json"),
            EventKind::DialogueLine,
        ),
        (
            include_str!("../../fixtures/dialogue/event_dialogue_ended.json"),
            EventKind::DialogueEnded,
        ),
        (
            include_str!("../../fixtures/dialogue/event_class_offer_available.json"),
            EventKind::ClassOfferAvailable,
        ),
        (
            include_str!("../../fixtures/dialogue/event_class_offer_withdrawn.json"),
            EventKind::ClassOfferWithdrawn,
        ),
        (
            include_str!("../../fixtures/dialogue/event_npc_event_completed.json"),
            EventKind::NpcEventCompleted,
        ),
        (
            include_str!("../../fixtures/dialogue/event_class_offer_available_event.json"),
            EventKind::ClassOfferAvailable,
        ),
    ] {
        let event: WorldEvent = roundtrip(raw);
        assert_eq!(event.body.kind(), kind);
    }
}

#[test]
fn a_line_without_choices_that_ends_the_talk_omits_nothing_required() {
    let event: WorldEvent = serde_json::from_value(json!({
        "seq": 1, "state_version": 2, "text": "대화", "kind": "dialogue_line",
        "payload": {
            "dialogue_id": "dlg_1", "npc_id": "gate_captain",
            "line": { "text": "가라.", "source": "template" },
            "choices": []
        }
    }))
    .unwrap();
    let EventBody::DialogueLine { ends, choices, .. } = event.body else {
        panic!("dialogue_line 이어야 한다");
    };
    assert!(!ends);
    assert!(choices.is_empty());
}

#[test]
fn dialogue_ended_outcome_is_optional() {
    let event: WorldEvent = serde_json::from_value(json!({
        "seq": 1, "state_version": 2, "text": "대화 끝", "kind": "dialogue_ended",
        "payload": { "dialogue_id": "dlg_1" }
    }))
    .unwrap();
    assert!(matches!(
        event.body,
        EventBody::DialogueEnded { outcome: None, .. }
    ));
}

#[test]
fn open_dialogue_fixture_roundtrips() {
    let open: OpenDialogue = roundtrip(include_str!(
        "../../fixtures/dialogue/snapshot_dialogue.json"
    ));
    assert_eq!(open.dialogue_id, "dlg_7");
    assert_eq!(open.choices.len(), 2);
    assert_eq!(open.line.source, LineSource::Template);
}
