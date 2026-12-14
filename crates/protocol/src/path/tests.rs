use living_world_domain::map::MapPoint;
use living_world_domain::world::static_world;
use living_world_rules::movement::{MovementMode, PathError, TravelPath, TravelSegment, find_path};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use super::*;
use crate::action::{ActionId, ActionRequest, ActionResponse};
use crate::error::ErrorCode;
use crate::event::{EventBody, WorldEvent};
use crate::snapshot::Movement;
use crate::version::StateVersion;

fn roundtrip<T: Serialize + DeserializeOwned>(raw: &str) -> T {
    let json: Value = serde_json::from_str(raw).unwrap();
    let parsed: T = serde_json::from_value(json.clone()).unwrap();
    assert_eq!(serde_json::to_value(&parsed).unwrap(), json);
    parsed
}

fn point(x: f64, y: f64) -> MapPoint {
    MapPoint { x, y }
}

#[test]
fn move_to_point_request_roundtrips_without_mode() {
    let request: ActionRequest = roundtrip(include_str!(
        "../../fixtures/path/action_move_to_point.json"
    ));
    assert_eq!(request.action_id, ActionId::MoveToPoint);
    assert_eq!(request.target, Some(point(62.5, 41.0)));
    assert_eq!(request.mode, None);
    assert_eq!(request.target_id, None);
}

#[test]
fn move_request_accepts_explicit_walk_mode() {
    let value = json!({
        "action_id": "move_to_point", "target": {"x": 1.0, "y": 2.0}, "mode": "walk",
        "expected_state_version": 1, "idempotency_key": "k"
    });
    let request: ActionRequest = serde_json::from_value(value.clone()).unwrap();
    assert_eq!(request.mode, Some(MoveMode::Walk));
    assert_eq!(serde_json::to_value(&request).unwrap(), value);
}

#[test]
fn unknown_mode_is_rejected_at_parse_time() {
    let value = json!({"x": 1.0, "y": 2.0, "mode": "flying"});
    assert!(serde_json::from_value::<PathPreviewQuery>(value).is_err());
}

#[test]
fn preview_query_defaults_to_walk() {
    let query: PathPreviewQuery =
        roundtrip(include_str!("../../fixtures/path/path_preview_query.json"));
    assert_eq!(query.target(), point(62.5, 41.0));
    let bare: PathPreviewQuery = serde_json::from_value(json!({"x": 1.0, "y": 2.0})).unwrap();
    assert_eq!(bare.mode, MoveMode::Walk);
}

#[test]
fn preview_ok_roundtrips_and_totals_match_segments() {
    let response: PathPreviewResponse =
        roundtrip(include_str!("../../fixtures/path/path_preview_ok.json"));
    let PathPreviewResponse::Ok(preview) = response else {
        panic!("ok 여야 한다");
    };
    assert_eq!(preview.state_version, StateVersion(1248));
    let path = preview.path;
    assert_eq!(path.points.len(), path.segments.len() + 1);
    assert_eq!(
        path.total_seconds,
        path.segments.iter().map(|s| s.seconds).sum::<u64>()
    );
}

#[test]
fn unreachable_rejection_is_422_in_preview_and_action_responses() {
    let preview: PathPreviewResponse = roundtrip(include_str!(
        "../../fixtures/path/path_preview_unreachable.json"
    ));
    let PathPreviewResponse::Rejected(error) = preview else {
        panic!("rejected 여야 한다");
    };
    assert_eq!(error.code, ErrorCode::Unreachable);
    assert_eq!(error.http_status(), 422);
    let action: ActionResponse = roundtrip(include_str!(
        "../../fixtures/path/action_rejected_unreachable.json"
    ));
    assert!(matches!(action, ActionResponse::Rejected(e) if e.code == ErrorCode::Unreachable));
}

#[test]
fn polyline_movement_has_path_and_no_route_fields() {
    let movement: Movement = roundtrip(include_str!("../../fixtures/path/movement_polyline.json"));
    assert!(movement.route.is_none() && movement.from.is_none() && movement.to.is_none());
    assert_eq!(movement.path.unwrap().points.len(), 3);
}

#[test]
fn point_events_roundtrip() {
    let started: WorldEvent = roundtrip(include_str!(
        "../../fixtures/path/event_move_started_point.json"
    ));
    assert!(matches!(
        started.body,
        EventBody::MoveStarted {
            path: Some(_),
            route: None,
            ..
        }
    ));
    let cancelled: WorldEvent = roundtrip(include_str!(
        "../../fixtures/path/event_move_cancelled_point.json"
    ));
    assert!(matches!(
        cancelled.body,
        EventBody::MoveCancelled {
            position: None,
            point: Some(_)
        }
    ));
    let completed: WorldEvent = roundtrip(include_str!(
        "../../fixtures/path/event_move_completed_point.json"
    ));
    assert!(matches!(
        completed.body,
        EventBody::MoveCompleted {
            location: None,
            point: Some(_)
        }
    ));
    let encounter: WorldEvent = roundtrip(include_str!(
        "../../fixtures/path/event_encounter_started_point.json"
    ));
    assert!(matches!(
        encounter.body,
        EventBody::EncounterStarted {
            position: None,
            point: Some(_),
            ..
        }
    ));
}

#[test]
fn travel_path_converts_with_totals() {
    let travel = TravelPath {
        mode: MovementMode::Walk,
        points: vec![point(0.0, 0.0), point(3.0, 4.0)],
        segments: vec![TravelSegment {
            distance_km: 5.0,
            seconds: 4500,
        }],
    };
    let view = PathView::from(&travel);
    assert_eq!(view.mode, MoveMode::Walk);
    assert_eq!(view.points, travel.points);
    assert_eq!(view.total_seconds, 4500);
    assert_eq!(view.total_distance_km, 5.0);
    assert_eq!(MovementMode::from(view.mode), MovementMode::Walk);
    assert_eq!(MovementMode::from(MoveMode::Run), MovementMode::Run);
}

#[test]
fn real_path_converts_and_serializes() {
    let map = static_world().unwrap().map;
    let path = find_path(
        &map,
        MovementMode::Walk,
        point(20.0, 20.0),
        point(24.0, 22.0),
    )
    .unwrap();
    let view = PathView::from(&path);
    assert_eq!(view.total_seconds, path.total_seconds());
    let value = serde_json::to_value(&view).unwrap();
    assert_eq!(value["mode"], "walk");
    assert_eq!(serde_json::from_value::<PathView>(value).unwrap(), view);
}

#[test]
fn path_errors_map_to_rejection_codes() {
    let p = point(1.0, 1.0);
    assert_eq!(
        ErrorCode::from(&PathError::Unreachable),
        ErrorCode::Unreachable
    );
    assert_eq!(
        ErrorCode::from(&PathError::Impassable(p)),
        ErrorCode::Unreachable
    );
    assert_eq!(
        ErrorCode::from(&PathError::OutOfBounds(p)),
        ErrorCode::InvalidAction
    );
}

#[test]
fn set_move_mode_action_and_mode_events_roundtrip() {
    let request: ActionRequest = roundtrip(include_str!(
        "../../fixtures/path/action_set_move_mode.json"
    ));
    assert_eq!(request.action_id, ActionId::SetMoveMode);
    assert_eq!(request.mode, Some(MoveMode::Run));
    let player: WorldEvent = roundtrip(include_str!(
        "../../fixtures/path/event_move_mode_changed_run.json"
    ));
    assert!(matches!(
        player.body,
        EventBody::MoveModeChanged {
            mode: MoveMode::Run,
            reason: MoveModeReason::Player,
            mode_switch: Some(_),
            ..
        }
    ));
    let depleted: WorldEvent = roundtrip(include_str!(
        "../../fixtures/path/event_move_mode_changed_depleted.json"
    ));
    assert!(matches!(
        depleted.body,
        EventBody::MoveModeChanged {
            mode: MoveMode::Walk,
            reason: MoveModeReason::StaminaDepleted,
            mode_switch: None,
            ..
        }
    ));
}

#[test]
fn running_movement_exposes_mode_and_planned_switch_and_old_movement_defaults_to_walk() {
    let running: Movement = roundtrip(include_str!("../../fixtures/path/movement_running.json"));
    assert_eq!(running.mode, MoveMode::Run);
    assert_eq!(running.mode_switch.unwrap().mode, MoveMode::Walk);
    let mut old = serde_json::to_value(&running).unwrap();
    old.as_object_mut().unwrap().remove("mode");
    old.as_object_mut().unwrap().remove("mode_switch");
    let parsed: Movement = serde_json::from_value(old).unwrap();
    assert_eq!(parsed.mode, MoveMode::Walk);
    assert!(parsed.mode_switch.is_none());
}
