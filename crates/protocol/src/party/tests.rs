use living_world_domain::EntityId;
use serde_json::json;

use super::*;
use crate::event::EventBody;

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
    ] {
        assert_eq!(serde_json::to_value(code).unwrap(), json!(name));
        assert_eq!(code.http_status(), status);
    }
}
