//! `GET /health`: 프로세스가 요청을 받을 수 있는지만 답한다.

use axum::Router;
use axum::routing::get;

/// 경로 표.
pub fn router() -> Router {
    Router::new().route("/health", get(health))
}

async fn health() -> &'static str {
    "ok"
}
