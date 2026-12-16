//! `GET /api/ai/status`: AI 모드·차단기·예산·계층별 계측 (읽기 전용, 운영·개발용).
//! `GET /api/ai/proposals`: 최근 `proposal_decided` 기록 (관리자용 읽기 전용, #329). 저장된 기록을 재시작 뒤에도 본다.
//! 월드 경로 밖이고 인증이 없다. 키·공급자 이름은 응답에 없다. 상태를 바꾸지 않는다.

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::get;
use axum::{Json, Router};
use living_world_protocol::{AiStatus, ProposalDecided};
use serde::Serialize;

use crate::app::AppState;
use crate::world::DEV_WORLD_ID;

/// `GET /api/ai/proposals` 응답: 오래된 것부터.
#[derive(Debug, Serialize)]
pub struct ProposalsView {
    pub recent: Vec<ProposalDecided>,
}

/// 경로 표 (`/api` 접두 아래에도 `app::router` 가 같은 경로를 둔다).
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/ai/status", get(status))
        .route("/ai/proposals", get(proposals))
}

async fn status(State(app): State<AppState>) -> Json<AiStatus> {
    Json(app.ai().status())
}

async fn proposals(State(app): State<AppState>) -> Result<Json<ProposalsView>, StatusCode> {
    let store = app.world(DEV_WORLD_ID).map_err(|_| StatusCode::NOT_FOUND)?;
    let recent = store
        .run(|state| state.proposals.recent().cloned().collect())
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    Ok(Json(ProposalsView { recent }))
}

#[cfg(test)]
mod tests;
