use serde_json::Value;

use super::*;

#[test]
fn codes_map_to_design_http_statuses() {
    let table = [
        (ErrorCode::StaleStateVersion, "STALE_STATE_VERSION", 409),
        (
            ErrorCode::IdempotencyKeyConflict,
            "IDEMPOTENCY_KEY_CONFLICT",
            422,
        ),
        (ErrorCode::InvalidAction, "INVALID_ACTION", 422),
        (ErrorCode::NotAdjacent, "NOT_ADJACENT", 422),
        (ErrorCode::AlreadyMoving, "ALREADY_MOVING", 422),
        (ErrorCode::NotMoving, "NOT_MOVING", 422),
        (ErrorCode::SquadFull, "SQUAD_FULL", 422),
        (ErrorCode::TargetNotFound, "TARGET_NOT_FOUND", 404),
    ];
    for (code, name, status) in table {
        assert_eq!(serde_json::to_value(code).unwrap(), Value::from(name));
        assert_eq!(code.http_status(), status);
    }
}
