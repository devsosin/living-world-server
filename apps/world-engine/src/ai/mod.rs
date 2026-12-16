//! `GET /api/ai/status`: AI 모드·차단기·예산·계층별 계측 (읽기 전용, 운영·개발용).
//! 월드 경로 밖이고 인증이 없다. 키·공급자 이름은 응답에 없다. 상태를 바꾸지 않는다.

use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};
use living_world_protocol::AiStatus;

use crate::app::AppState;

/// 경로 표 (`/api` 접두 아래에도 `app::router` 가 같은 경로를 둔다).
pub fn router() -> Router<AppState> {
    Router::new().route("/ai/status", get(status))
}

async fn status(State(app): State<AppState>) -> Json<AiStatus> {
    Json(app.ai().status())
}

#[cfg(test)]
mod tests;
