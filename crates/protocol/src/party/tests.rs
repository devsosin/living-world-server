use living_world_domain::EntityId;
use living_world_domain::map::MapPoint;
use serde_json::json;

use super::*;
use crate::event::EventBody;
use crate::path::MoveMode;

#[test]
fn party_events_use_the_documented_kinds_and_shapes() {
    let updated = EventBody::PartyUpdated {
        party: Some(PartyView {
            id: 3,
            leader: EntityId(7),
            members: vec![PartyMemberView {
                character_ref: EntityId(7),
                name: "가온".into(),
                online: true,
            }],
            travel: None,
        }),
    };
    assert_eq!(
        serde_json::to_value(&updated).unwrap(),
        json!({"kind": "party_updated", "payload": {"party": {
            "id": 3, "leader": 7,
            "members": [{"character_ref": 7, "name": "가온", "online": true}]}}})
    );
    let left = EventBody::PartyUpdated { party: None };
    assert_eq!(
        serde_json::to_value(&left).unwrap(),
        json!({"kind": "party_updated", "payload": {"party": null}})
    );
    let ended = EventBody::PartyInviteEnded {
        invite_id: 2,
        reason: InviteEnd::Expired,
    };
    assert_eq!(
        serde_json::to_value(&ended).unwrap(),
        json!({"kind": "party_invite_ended", "payload": {"invite_id": 2, "reason": "expired"}})
    );
    let received = EventBody::PartyInviteReceived {
        invite: PartyInviteView {
            invite_id: 2,
            from: EntityId(7),
            from_name: "가온".into(),
            expires_at_ms: 60_000,
        },
    };
    let back: EventBody = serde_json::from_value(serde_json::to_value(&received).unwrap()).unwrap();
    assert_eq!(back, received);
}

#[test]
fn party_action_ids_and_error_codes_are_snake_and_screaming_case() {
    use crate::action::ActionId;
    use crate::error::ErrorCode;
    assert_eq!(
        serde_json::to_value(ActionId::PartyTransfer).unwrap(),
        json!("party_transfer")
    );
    for (code, name, status) in [
        (ErrorCode::PartyFull, "PARTY_FULL", 422),
        (ErrorCode::AlreadyInParty, "ALREADY_IN_PARTY", 422),
        (ErrorCode::InviteExpired, "INVITE_EXPIRED", 422),
        (ErrorCode::NotPartyLeader, "NOT_PARTY_LEADER", 403),
        (ErrorCode::WorldFull, "WORLD_FULL", 422),
        (ErrorCode::SignupClosed, "SIGNUP_CLOSED", 422),
        (ErrorCode::SessionReplaced, "SESSION_REPLACED", 409),
        (ErrorCode::ChatRateLimited, "CHAT_RATE_LIMITED", 429),
        (ErrorCode::ChatMuted, "CHAT_MUTED", 403),
        (ErrorCode::ChatInvalid, "CHAT_INVALID", 422),
        (ErrorCode::WorldPaused, "WORLD_PAUSED", 422),
    ] {
        assert_eq!(serde_json::to_value(code).unwrap(), json!(name));
        assert_eq!(code.http_status(), status);
    }
}

#[test]
fn party_move_events_and_snapshot_use_the_documented_shapes() {
    let proposal = PartyMoveView {
        move_id: "pm_1".into(),
        state: PartyMoveState::ReadyCheck,
        target: MapPoint { x: 3.0, y: 4.0 },
        target_name: Some("북쪽 숲".into()),
        proposed_by: EntityId(7),
        mode: MoveMode::Run,
        deadline_ms: Some(30_000),
        ready: Some(vec![EntityId(7)]),
        speed_kmh: 5.5,
        slowest: EntityId(8),
        participants: None,
    };
    let proposed = EventBody::PartyMoveProposed {
        travel: proposal.clone(),
    };
    assert_eq!(
        serde_json::to_value(&proposed).unwrap(),
        json!({"kind": "party_move_proposed", "payload": {"move": {
            "move_id": "pm_1", "state": "ready_check", "target": {"x": 3.0, "y": 4.0},
            "target_name": "북쪽 숲", "proposed_by": 7, "mode": "run", "deadline_ms": 30000,
            "ready": [7], "speed_kmh": 5.5, "slowest": 8}}})
    );
    let departed = EventBody::PartyMoveDeparted {
        travel: PartyMoveView {
            state: PartyMoveState::Departed,
            deadline_ms: None,
            ready: None,
            participants: Some(vec![EntityId(7), EntityId(8)]),
            ..proposal
        },
        stayed: vec![EntityId(9)],
    };
    let value = serde_json::to_value(&departed).unwrap();
    assert_eq!(value["kind"], "party_move_departed");
    assert_eq!(value["payload"]["stayed"], json!([9]));
    assert_eq!(value["payload"]["move"]["participants"], json!([7, 8]));
    assert!(value["payload"]["move"].get("deadline_ms").is_none());
    assert_eq!(
        serde_json::to_value(EventBody::PartyMoveReady {
            move_id: "pm_1".into(),
            member: EntityId(8),
            ready: false,
        })
        .unwrap(),
        json!({"kind": "party_move_ready", "payload": {"move_id": "pm_1", "member": 8, "ready": false}})
    );
    assert_eq!(
        serde_json::to_value(EventBody::PartyMoveEnded {
            move_id: "pm_d9".into(),
            reason: MoveEnd::Split,
        })
        .unwrap(),
        json!({"kind": "party_move_ended", "payload": {"move_id": "pm_d9", "reason": "split"}})
    );
}
