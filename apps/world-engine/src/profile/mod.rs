//! 계정의 캐릭터: `GET /me` (계정과 캐릭터 목록)와 `POST /characters` (가입: 시작 상태의 새 캐릭터, D-184).
//! 로그인이 필요하다 (세션 없는 호출자는 계정이 없다). 월드를 만지는 길은 모두 `WorldState::enroll` / `Roster` 의 소유 장부를 거친다.

mod handler;
mod name;

use axum::Router;
use axum::routing::{get, post};

use crate::app::AppState;

/// 경로 표.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/me", get(handler::me))
        .route("/characters", post(handler::create_character))
}
