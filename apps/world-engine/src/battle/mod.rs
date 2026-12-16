//! 전투 런타임: 전투 하나를 서버 고정 틱으로 돌리고(틱 루프 태스크) 프레임을 WebSocket 으로 낸다.
//! 입력(`POST /actions` + `battle_id`)은 검증 뒤 다음 틱에 적용한다. 시작·끝만 월드 이벤트와 시계를 건드린다.
//! handler → usecase → repository(전투 레지스트리) 한 방향이고, 틱 판정은 모두 `rules` 가 한다.
//! 끝난 전투는 다시 보기 기록(`record`)으로 저장한다 (SRV-151).

mod constants;
mod handler;
mod record;
mod repository;
mod session;
mod types;
mod usecase;

use axum::Router;
use axum::routing::get;

use crate::app::AppState;

pub(crate) use handler::submit_input;
pub use record::{
    StoredVerifyError, Verdict, VerifyError, prune_expired, spawn_pruner, verify, verify_stored,
};
pub use repository::BattleRegistry;
pub use types::{BattleReport, EndHook, StartBattle};
pub(crate) use usecase::{snapshot, start};

/// 다시 보기 경로 표 (`/api` 아래에도 같은 경로).
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/characters/{id}/battles", get(handler::battles))
        .route("/battles/{battle_id}/replay", get(handler::replay))
}

#[cfg(test)]
mod tests;
