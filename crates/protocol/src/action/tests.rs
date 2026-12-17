use serde_json::{Value, json};

use super::*;
use crate::error::{ApiError, ErrorCode};
use crate::version::StateVersion;

/// design/15 요청 예시를 그대로 파싱하고 다시 직렬화한다.
#[test]
fn design_request_example_roundtrips() {
    let json = json!({
        "action_id": "move_to_location",
        "target_id": "north_forest",
        "expected_state_version": 1248,
        "idempotency_key": "unique-request-id"
    });
    let req: ActionRequest = serde_json::from_value(json.clone()).unwrap();
    assert_eq!(req.action_id, ActionId::MoveToLocation);
    assert_eq!(req.target_id.as_deref(), Some("north_forest"));
    assert_eq!(req.expected_state_version, StateVersion(1248));
    assert_eq!(serde_json::to_value(&req).unwrap(), json);
}

#[test]
fn request_without_target_omits_field() {
    let json = json!({
        "action_id": "cancel_move",
        "expected_state_version": 7,
        "idempotency_key": "k"
    });
    let req: ActionRequest = serde_json::from_value(json.clone()).unwrap();
    assert_eq!(req.target_id, None);
    assert_eq!(serde_json::to_value(&req).unwrap(), json);
}

#[test]
fn every_action_id_has_snake_case_name() {
    let ids = [
        (ActionId::MoveToLocation, "move_to_location"),
        (ActionId::CancelMove, "cancel_move"),
        (ActionId::EnlistUnit, "enlist_unit"),
        (ActionId::ReleaseUnit, "release_unit"),
        (ActionId::ReplaceUnit, "replace_unit"),
        (ActionId::SetTactic, "set_tactic"),
        (ActionId::SetFormation, "set_formation"),
        (ActionId::Rest, "rest"),
    ];
    for (id, name) in ids {
        assert_eq!(serde_json::to_value(id).unwrap(), Value::from(name));
    }
}

#[test]
fn unknown_action_id_is_rejected() {
    let json =
        json!({"action_id": "inspect_map", "expected_state_version": 1, "idempotency_key": "k"});
    assert!(serde_json::from_value::<ActionRequest>(json).is_err());
}

/// design/15 성공 응답 예시 (게임 시각은 초 단위 값으로 바꾼 PHASE 0 형태).
#[test]
fn design_accepted_example_roundtrips() {
    let json = json!({
        "status": "accepted",
        "action_job_id": "job_301",
        "game_start_seconds": 1_000_000,
        "game_end_seconds": 1_001_800,
        "real_duration_seconds": 300,
        "state_version": 1249,
        "available_actions": ["cancel_move"]
    });
    let res: ActionResponse = serde_json::from_value(json.clone()).unwrap();
    let ActionResponse::Accepted(ok) = &res else {
        panic!("accepted expected");
    };
    assert_eq!(ok.real_duration_seconds, 300);
    assert_eq!(ok.available_actions, vec![ActionId::CancelMove]);
    assert_eq!(serde_json::to_value(&res).unwrap(), json);
}

#[test]
fn instant_action_has_null_game_times() {
    let json = json!({
        "status": "accepted",
        "action_job_id": "job_302",
        "game_start_seconds": null,
        "game_end_seconds": null,
        "real_duration_seconds": 0,
        "state_version": 1250,
        "available_actions": []
    });
    let res: ActionResponse = serde_json::from_value(json.clone()).unwrap();
    assert_eq!(serde_json::to_value(&res).unwrap(), json);
}

#[test]
fn rejected_response_roundtrips() {
    let json = json!({
        "status": "rejected",
        "code": "STALE_STATE_VERSION",
        "message": "상태가 바뀌었습니다",
        "state_version": 1300
    });
    let res: ActionResponse = serde_json::from_value(json.clone()).unwrap();
    assert_eq!(
        res,
        ActionResponse::Rejected(ApiError {
            code: ErrorCode::StaleStateVersion,
            message: "상태가 바뀌었습니다".into(),
            state_version: StateVersion(1300),
        })
    );
    assert_eq!(serde_json::to_value(&res).unwrap(), json);
}

#[test]
fn replace_request_carries_both_targets() {
    let json = json!({
        "action_id": "replace_unit",
        "target_id": "50",
        "replace_target_id": "3",
        "expected_state_version": 9,
        "idempotency_key": "k"
    });
    let req: ActionRequest = serde_json::from_value(json.clone()).unwrap();
    assert_eq!(req.action_id, ActionId::ReplaceUnit);
    assert_eq!(req.replace_target_id.as_deref(), Some("3"));
    assert_eq!(serde_json::to_value(&req).unwrap(), json);
}

#[test]
fn phase2_action_ids_have_snake_case_names() {
    let ids = [
        (ActionId::EquipItem, "equip_item"),
        (ActionId::UnequipItem, "unequip_item"),
        (ActionId::UseItem, "use_item"),
        (ActionId::DiscardItem, "discard_item"),
        (ActionId::ClaimLoot, "claim_loot"),
        (ActionId::ChooseStartingWeapon, "choose_starting_weapon"),
        (ActionId::ChooseClass, "choose_class"),
        (ActionId::AdvanceClass, "advance_class"),
        (ActionId::InvestigateSign, "investigate_sign"),
        (ActionId::EnterDungeon, "enter_dungeon"),
        (ActionId::ChooseRoom, "choose_room"),
        (ActionId::ResolveTrap, "resolve_trap"),
        (ActionId::UseRestRoom, "use_rest_room"),
        (ActionId::LeaveDungeon, "leave_dungeon"),
        (ActionId::BuyItem, "buy_item"),
        (ActionId::SellItem, "sell_item"),
        (ActionId::SellBulk, "sell_bulk"),
        (ActionId::RecruitMercenary, "recruit_mercenary"),
        (ActionId::DismissUnit, "dismiss_unit"),
        (ActionId::FeedUnit, "feed_unit"),
        (ActionId::TrainDummy, "train_dummy"),
        (ActionId::StartTraining, "start_training"),
        (ActionId::StopTraining, "stop_training"),
    ];
    for (id, name) in ids {
        assert_eq!(serde_json::to_value(id).unwrap(), Value::from(name));
    }
}

#[test]
fn phase1_request_json_still_parses_with_phase2_fields_absent() {
    let req: ActionRequest = serde_json::from_value(json!({
        "action_id": "rest", "expected_state_version": 1, "idempotency_key": "k"
    }))
    .unwrap();
    assert!(
        req.slot.is_none() && req.count.is_none() && req.choice.is_none() && req.filter.is_none()
    );
}
