//! 확정 이벤트 WebSocket 구독: 접속 → (resume 또는 스냅샷) → 순서대로 실시간 이벤트.
//! 전투 프레임(`battle_frame`/`battle_snapshot`)도 같은 소켓으로 `seq` 없이 흐른다.

mod constants;
mod frame;
mod handler;
mod outbound;
mod session;

use axum::Router;
use axum::routing::get;

use crate::app::AppState;

/// 경로 표.
pub fn router() -> Router<AppState> {
    Router::new().route("/worlds/{world_id}/ws", get(handler::subscribe))
}
