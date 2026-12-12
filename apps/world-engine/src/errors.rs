//! 도메인 오류 → HTTP 응답. 상태 코드와 본문 모양은 여기서만 정한다.

use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use living_world_protocol::{ActionResponse, ApiError, ErrorCode, StateVersion};

use crate::world::WorldError;

impl IntoResponse for WorldError {
    fn into_response(self) -> Response {
        match self {
            WorldError::Rejected(error) => rejected(error),
            WorldError::NotFound(id) => rejected(ApiError {
                code: ErrorCode::TargetNotFound,
                message: format!("월드를 찾을 수 없다: {id}"),
                state_version: StateVersion(0),
            }),
            WorldError::Unavailable => StatusCode::SERVICE_UNAVAILABLE.into_response(),
        }
    }
}

fn rejected(error: ApiError) -> Response {
    let status = StatusCode::from_u16(error.http_status()).unwrap_or(StatusCode::BAD_REQUEST);
    (status, Json(ActionResponse::Rejected(error))).into_response()
}
