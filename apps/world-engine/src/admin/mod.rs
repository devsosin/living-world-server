//! 관리자 경로 `/admin/*` (SRV-179, D-194): `WORLD_ADMIN_TOKEN` 이 있을 때만 켜지고(없으면 경로가 없어 404), 모든 요청은 `Authorization: Bearer <토큰>` 이 맞아야 한다.
//! 역할은 하나(관리자 토큰)이고 계정이 없다. 토큰 값은 로그·응답 어디에도 쓰지 않는다. 일반 클라이언트가 쓰는 경로가 아니다.

mod chat;
mod claim;
mod ops;
mod proposals;

use axum::Json;
use axum::Router;
use axum::extract::{Request, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use serde_json::json;

use crate::app::AppState;

/// 관리자 경로 오류: 상태 코드와 `{ "error": 코드 }` 본문.
#[derive(Debug)]
pub(crate) enum AdminError {
    Unauthorized,
    NotFound,
    BadRequest(&'static str),
    /// 항목이 이미 결정됐거나 다른 요청이 먼저 처리했다.
    Conflict(&'static str),
    Unavailable,
}

impl IntoResponse for AdminError {
    fn into_response(self) -> Response {
        let (status, code) = match self {
            AdminError::Unauthorized => (StatusCode::UNAUTHORIZED, "unauthorized"),
            AdminError::NotFound => (StatusCode::NOT_FOUND, "not_found"),
            AdminError::BadRequest(code) => (StatusCode::BAD_REQUEST, code),
            AdminError::Conflict(code) => (StatusCode::CONFLICT, code),
            AdminError::Unavailable => (StatusCode::SERVICE_UNAVAILABLE, "unavailable"),
        };
        (status, Json(json!({ "error": code }))).into_response()
    }
}

/// 경로 표. 토큰이 없으면 빈 라우터라 `/admin/*` 가 404 다 (`/api` 접두 아래에도 `app::router` 가 같은 경로를 둔다).
pub fn router(app: &AppState) -> Router {
    if app.admin_token().is_none() {
        return Router::new();
    }
    Router::new()
        .route("/admin/proposals", get(proposals::list))
        .route(
            "/admin/proposals/{id}",
            get(proposals::detail).put(proposals::edit),
        )
        .route("/admin/proposals/{id}/approve", post(proposals::approve))
        .route("/admin/proposals/{id}/reject", post(proposals::reject))
        .route(
            "/admin/accounts/{id}/claim-character",
            post(claim::claim_character),
        )
        .route("/admin/world", get(ops::status))
        .route("/admin/world/pause", post(ops::pause))
        .route("/admin/world/resume", post(ops::resume))
        .route("/admin/events/{id}/cancel", post(ops::cancel_event))
        .route("/admin/audit", get(ops::audit))
        .route("/admin/logs", get(ops::logs))
        .route("/admin/chat/reports", get(chat::reports))
        .route("/admin/chat/mutes", get(chat::mutes))
        .route(
            "/admin/chat/mutes/{character_id}",
            put(chat::set_mute).delete(chat::clear_mute),
        )
        .route_layer(middleware::from_fn_with_state(app.clone(), require_token))
        .with_state(app.clone())
}

async fn require_token(State(app): State<AppState>, request: Request, next: Next) -> Response {
    let allowed = app
        .admin_token()
        .zip(bearer(request.headers()))
        .is_some_and(|(token, given)| same_secret(given, token));
    if allowed {
        next.run(request).await
    } else {
        AdminError::Unauthorized.into_response()
    }
}

/// `Authorization: Bearer <값>` 의 값.
pub(crate) fn bearer(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
}

/// 길이가 같으면 모든 바이트를 비교해 시간 차로 값을 짐작하지 못하게 한다.
pub(crate) fn same_secret(given: &str, expected: &str) -> bool {
    given.len() == expected.len()
        && given
            .bytes()
            .zip(expected.bytes())
            .fold(0u8, |diff, (a, b)| diff | (a ^ b))
            == 0
}

#[cfg(test)]
mod tests;
