use serde_json::{Value, json};

use super::*;
use crate::event::{EventBody, EventKind, WorldEvent};

fn event(json: &str) -> WorldEvent {
    let value: Value = serde_json::from_str(json).unwrap();
    let event: WorldEvent = serde_json::from_value(value.clone()).unwrap();
    assert_eq!(serde_json::to_value(&event).unwrap(), value);
    event
}

#[test]
fn rest_started_fixture_roundtrips() {
    let event = event(include_str!("../../fixtures/rest/event_rest_started.json"));
    assert_eq!(event.body.kind(), EventKind::RestStarted);
    let EventBody::RestStarted {
        place,
        full_at_seconds,
        hp,
        ..
    } = event.body
    else {
        panic!("rest_started 여야 한다");
    };
    assert_eq!(place, RestPlace::Settlement);
    assert!(full_at_seconds.0 > 0);
    assert_eq!(hp, 12);
}

#[test]
fn rest_ended_fixture_roundtrips_for_each_reason() {
    for (file, reason) in [
        (
            include_str!("../../fixtures/rest/event_rest_ended_completed.json"),
            RestEndReason::Completed,
        ),
        (
            include_str!("../../fixtures/rest/event_rest_ended_moved.json"),
            RestEndReason::Moved,
        ),
    ] {
        let event = event(file);
        assert!(matches!(event.body, EventBody::RestEnded { reason: r, .. } if r == reason));
    }
}

#[test]
fn rest_end_reasons_use_snake_case() {
    assert_eq!(
        serde_json::to_value(RestEndReason::Battle).unwrap(),
        json!("battle")
    );
}

#[test]
fn snapshot_rest_view_roundtrips_and_rest_action_has_no_target() {
    let view: RestView =
        serde_json::from_str(include_str!("../../fixtures/rest/snapshot_rest.json")).unwrap();
    assert_eq!(view.place, RestPlace::Field);
    let request: crate::ActionRequest =
        serde_json::from_str(include_str!("../../fixtures/rest/action_rest.json")).unwrap();
    assert_eq!(request.action_id, crate::ActionId::Rest);
    assert_eq!(request.target_id, None);
}
