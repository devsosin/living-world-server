use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use super::*;
use crate::event::{EventBody, EventKind, WorldEvent};
use crate::version::{EventSeq, StateVersion};

fn roundtrip<T: Serialize + DeserializeOwned>(raw: &str) -> T {
    let value: Value = serde_json::from_str(raw).unwrap();
    let parsed: T = serde_json::from_value(value.clone()).unwrap();
    assert_eq!(serde_json::to_value(&parsed).unwrap(), value);
    parsed
}

#[test]
fn fixtures_roundtrip() {
    let view: AiView = roundtrip(include_str!("../../fixtures/ai/view.json"));
    assert_eq!(view.mode, AiMode::Off);
    let status: AiStatus = roundtrip(include_str!("../../fixtures/ai/status.json"));
    assert_eq!(status.by_layer.len(), AiLayer::ALL.len());
    assert_eq!(status.by_layer[&AiLayer::Individual].fallbacks, 1);
    let staging: EventStaging = roundtrip(include_str!("../../fixtures/ai/staging.json"));
    assert_eq!(staging.source, LineSource::Template);
    let decided: ProposalDecided =
        roundtrip(include_str!("../../fixtures/ai/proposal_decided.json"));
    assert_eq!(decided.source, DecisionSource::Policy);
}

#[test]
fn mode_names_and_default() {
    assert_eq!(AiMode::default(), AiMode::Off);
    for (mode, name) in [
        (AiMode::Off, "off"),
        (AiMode::Mock, "mock"),
        (AiMode::Record, "record"),
        (AiMode::Replay, "replay"),
        (AiMode::Live, "live"),
    ] {
        assert_eq!(serde_json::to_value(mode).unwrap(), json!(name));
    }
}

#[test]
fn event_without_staging_reads_and_omits_it() {
    let raw = json!({
        "seq": 5, "state_version": 9, "text": "서술",
        "kind": "move_completed", "payload": {}
    });
    let event: WorldEvent = serde_json::from_value(raw).unwrap();
    assert_eq!(event.staging, None);
    assert!(
        serde_json::to_value(&event)
            .unwrap()
            .get("staging")
            .is_none()
    );
    let with = WorldEvent {
        seq: EventSeq(1),
        state_version: StateVersion(1),
        text: "문장".into(),
        staging: Some(EventStaging {
            text: "문장".into(),
            source: LineSource::Template,
        }),
        body: EventBody::MoveCompleted {
            location: None,
            point: None,
        },
    };
    let value = serde_json::to_value(&with).unwrap();
    assert_eq!(value["staging"]["source"], "template");
    assert_eq!(serde_json::from_value::<WorldEvent>(value).unwrap(), with);
}

#[test]
fn proposal_fixtures_roundtrip_and_reject_unknown_fields() {
    let chief: ProposalEnvelope = roundtrip(include_str!("../../fixtures/ai/proposal_chief.json"));
    assert!(matches!(chief.body, ProposalBody::Chief { .. }));
    let world: ProposalEnvelope = roundtrip(include_str!("../../fixtures/ai/proposal_world.json"));
    assert!(matches!(world.body, ProposalBody::World { .. }));
    let extra = r#"{"type":"world","template_id":"a","region_id":"b","gold":9}"#;
    assert!(serde_json::from_str::<ProposalBody>(extra).is_err());
}

#[test]
fn proposal_command_uses_kind_and_payload() {
    let envelope: ProposalEnvelope =
        roundtrip(include_str!("../../fixtures/ai/proposal_chief.json"));
    let command = crate::Command::Proposal(envelope.clone());
    let value = serde_json::to_value(&command).unwrap();
    assert_eq!(value["kind"], "proposal");
    assert_eq!(value["payload"]["proposer"], "redfang_orcs");
    assert_eq!(command.kind(), "proposal");
    assert_eq!(
        serde_json::from_value::<crate::Command>(value).unwrap(),
        command
    );
}

#[test]
fn reject_reason_codes_are_stable_snake_case() {
    assert_eq!(RejectReason::StaleVersion.code(), "stale_version");
    assert_eq!(
        serde_json::to_value(RejectReason::ChiefRule).unwrap(),
        json!("chief_rule")
    );
}

#[test]
fn staging_updated_roundtrips_and_names_the_event_it_restages() {
    let event: WorldEvent = roundtrip(include_str!("../../fixtures/ai/event_staging_updated.json"));
    assert_eq!(event.body.kind(), EventKind::StagingUpdated);
    let EventBody::StagingUpdated { event_seq, staging } = event.body else {
        panic!("staging_updated 여야 한다");
    };
    assert!(event_seq < event.seq, "갱신은 대상 이벤트보다 뒤 seq 다");
    assert_eq!(staging.source, LineSource::Ai);
}
