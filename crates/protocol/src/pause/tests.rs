use serde_json::Value;

use super::*;
use crate::event::{EventBody, EventKind, WorldEvent};
use crate::{ActionId, ActionRequest};

fn event(json: &str) -> WorldEvent {
    let value: Value = serde_json::from_str(json).unwrap();
    let event: WorldEvent = serde_json::from_value(value.clone()).unwrap();
    assert_eq!(serde_json::to_value(&event).unwrap(), value);
    event
}

#[test]
fn a_move_request_without_the_field_means_continue_and_false_roundtrips() {
    let old: ActionRequest = serde_json::from_str(include_str!(
        "../../fixtures/path/action_move_to_point.json"
    ))
    .unwrap();
    assert_eq!(old.continue_after_battle, None, "생략 = 서버가 켬으로 본다");
    let off: ActionRequest = serde_json::from_str(include_str!(
        "../../fixtures/pause/action_move_continue_off.json"
    ))
    .unwrap();
    assert_eq!(off.continue_after_battle, Some(false));
    let value = serde_json::to_value(&old).unwrap();
    assert!(value.get("continue_after_battle").is_none());
}

#[test]
fn resume_move_has_no_target() {
    let request: ActionRequest =
        serde_json::from_str(include_str!("../../fixtures/pause/action_resume_move.json")).unwrap();
    assert_eq!(request.action_id, ActionId::ResumeMove);
    assert_eq!(request.target_id, None);
}

#[test]
fn move_paused_and_resumed_move_started_fixtures_roundtrip() {
    let paused = event(include_str!(
        "../../fixtures/pause/event_move_paused_low_hp.json"
    ));
    assert_eq!(paused.body.kind(), EventKind::MovePaused);
    assert!(matches!(
        paused.body,
        EventBody::MovePaused {
            reason: PauseReason::LowHp,
            ..
        }
    ));
    let resumed = event(include_str!(
        "../../fixtures/pause/event_move_started_resumed.json"
    ));
    assert!(matches!(
        resumed.body,
        EventBody::MoveStarted { resumed: true, .. }
    ));
}

#[test]
fn paused_move_view_roundtrips() {
    let view: PausedMove = serde_json::from_str(include_str!(
        "../../fixtures/pause/snapshot_paused_move.json"
    ))
    .unwrap();
    assert_eq!(view.reason, PauseReason::Defeat);
    assert_eq!(view.mode, MoveMode::Walk);
    assert_eq!(
        serde_json::to_value(&view).unwrap(),
        serde_json::from_str::<Value>(include_str!(
            "../../fixtures/pause/snapshot_paused_move.json"
        ))
        .unwrap()
    );
}
