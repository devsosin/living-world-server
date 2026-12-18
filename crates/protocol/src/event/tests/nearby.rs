use living_world_domain::ids::LocationId;
use living_world_domain::map::Terrain;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use super::*;
use crate::action::{ActionId, ActionRequest, ActionResponse};
use crate::error::ErrorCode;
use crate::snapshot::{Attitude, Bearing, NearbyId, NearbyKind, NearbyTier, NearbyView, Trend};

fn roundtrip<T: Serialize + DeserializeOwned>(raw: &str) -> T {
    let json: Value = serde_json::from_str(raw).unwrap();
    let parsed: T = serde_json::from_value(json.clone()).unwrap();
    assert_eq!(serde_json::to_value(&parsed).unwrap(), json);
    parsed
}

fn narration(raw: &str) -> (WorldEvent, Narration) {
    let event: WorldEvent = roundtrip(raw);
    let EventBody::Narration(payload) = event.body.clone() else {
        panic!("narration 이어야 한다");
    };
    (event, payload)
}

#[test]
fn nearby_view_roundtrips_with_every_tier_and_kind() {
    let view: NearbyView = roundtrip(include_str!("../../../fixtures/nearby/nearby_view.json"));
    assert_eq!(view.entries.len(), 4);
    let first = &view.entries[0];
    assert_eq!(first.id, NearbyId("rm_12".into()));
    assert_eq!(
        (
            first.kind,
            first.tier,
            first.attitude,
            first.bearing,
            first.trend
        ),
        (
            NearbyKind::MonsterGroup,
            NearbyTier::Near,
            Attitude::Hostile,
            Bearing::Ne,
            Some(Trend::Approaching)
        )
    );
    let landmark = &view.entries[3];
    assert_eq!(
        landmark.location_id,
        Some(LocationId::new("ruined_watchtower"))
    );
    assert!(view.entries[2].size.is_none() && view.entries[2].trend.is_none());
}

#[test]
fn nearby_view_never_carries_coordinates() {
    let value: Value =
        serde_json::from_str(include_str!("../../../fixtures/nearby/nearby_view.json")).unwrap();
    for entry in value["entries"].as_array().unwrap() {
        for key in ["x", "y", "point", "position", "coordinates"] {
            assert!(entry.get(key).is_none(), "{key} 는 주면 안 된다");
        }
    }
}

#[test]
fn nearby_updated_is_not_a_versioned_world_event() {
    let raw = include_str!("../../../fixtures/nearby/event_nearby_updated.json");
    let NearbyMessage::NearbyUpdated(view) = roundtrip::<NearbyMessage>(raw);
    assert_eq!(view.entries.len(), 1);
    let value: Value = serde_json::from_str(raw).unwrap();
    assert!(value.get("seq").is_none() && value.get("state_version").is_none());
    assert!(serde_json::from_str::<WorldEvent>(raw).is_err());
}

#[test]
fn nearby_updated_has_no_world_event_kind() {
    let value = serde_json::json!("nearby_updated");
    assert!(serde_json::from_value::<EventKind>(value).is_err());
}

#[test]
fn narration_fixtures_roundtrip_with_trigger_values() {
    let (event, payload) = narration(include_str!(
        "../../../fixtures/nearby/event_narration_terrain_change.json"
    ));
    assert_eq!(event.body.kind(), EventKind::Narration);
    assert_eq!(
        (payload.trigger, payload.terrain),
        (NarrationTrigger::TerrainChange, Some(Terrain::Forest))
    );
    let (_, payload) = narration(include_str!(
        "../../../fixtures/nearby/event_narration_landmark_passed.json"
    ));
    assert_eq!(
        payload.location_id,
        Some(LocationId::new("ruined_watchtower"))
    );
    let (_, payload) = narration(include_str!(
        "../../../fixtures/nearby/event_narration_progress.json"
    ));
    assert_eq!(payload.remaining_km, Some(4.0));
    let (_, payload) = narration(include_str!(
        "../../../fixtures/nearby/event_narration_traveller_meeting.json"
    ));
    assert_eq!(
        (payload.trigger, payload.variant.as_deref()),
        (NarrationTrigger::TravellerSeen, Some("meeting"))
    );
    narration(include_str!(
        "../../../fixtures/nearby/event_narration_time_of_day.json"
    ));
    narration(include_str!(
        "../../../fixtures/nearby/event_narration_sign_ahead.json"
    ));
}

#[test]
fn narration_keeps_state_version_and_appears_in_the_events_page() {
    let page: EventsPage = roundtrip(include_str!(
        "../../../fixtures/nearby/events_page_with_narration.json"
    ));
    assert!(
        page.events
            .iter()
            .all(|e| e.body.kind() == EventKind::Narration)
    );
    assert!(
        page.events
            .iter()
            .all(|e| e.state_version == page.state_version)
    );
}

#[test]
fn encounter_started_carries_optional_source_and_roamer() {
    let event: WorldEvent = roundtrip(include_str!(
        "../../../fixtures/nearby/event_encounter_started_noticed.json"
    ));
    let EventBody::EncounterStarted {
        source, roamer_id, ..
    } = event.body
    else {
        panic!("encounter_started 여야 한다");
    };
    assert_eq!(source, Some(EncounterSource::Noticed));
    assert_eq!(roamer_id, Some(NearbyId("rm_12".into())));
}

#[test]
fn phase0_encounter_fixtures_still_parse_without_the_new_fields() {
    let event: WorldEvent = roundtrip(include_str!(
        "../../../fixtures/path/event_encounter_started_point.json"
    ));
    assert!(matches!(
        event.body,
        EventBody::EncounterStarted {
            source: None,
            roamer_id: None,
            ..
        }
    ));
}

#[test]
fn approach_nearby_request_and_target_not_found_roundtrip() {
    let request: ActionRequest = roundtrip(include_str!(
        "../../../fixtures/nearby/action_approach_nearby.json"
    ));
    assert_eq!(request.action_id, ActionId::ApproachNearby);
    assert_eq!(request.target_id.as_deref(), Some("rm_7"));
    let rejected: ActionResponse = roundtrip(include_str!(
        "../../../fixtures/nearby/action_rejected_target_not_found.json"
    ));
    assert!(matches!(rejected, ActionResponse::Rejected(e)
        if e.code == ErrorCode::TargetNotFound && e.http_status() == 404));
}

#[test]
fn notable_hint_is_optional_and_never_carries_variant_details() {
    let view: NearbyView = roundtrip(include_str!("../../../fixtures/nearby/nearby_view.json"));
    let notable: Vec<_> = view
        .entries
        .iter()
        .filter(|e| e.notable == Some(true))
        .collect();
    assert_eq!(notable.len(), 1);
    let raw = serde_json::to_string(&view).unwrap();
    assert!(!raw.contains("rarity") && !raw.contains("title") && !raw.contains("traits"));
}

#[test]
fn session_replaced_is_a_seqless_connection_message() {
    let message = serde_json::to_value(SessionMessage::replaced()).unwrap();
    assert_eq!(
        message,
        serde_json::json!({"kind": "session_replaced", "payload": {"code": "SESSION_REPLACED"}})
    );
    let back: SessionMessage = serde_json::from_value(message).unwrap();
    assert_eq!(back, SessionMessage::replaced());
}
