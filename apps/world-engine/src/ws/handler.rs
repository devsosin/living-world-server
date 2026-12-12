//! `GET /worlds/{world_id}/ws` 업그레이드. 월드를 확인한 뒤 연결 하나를 `session` 에 넘긴다.

use axum::extract::ws::WebSocketUpgrade;
use axum::extract::{Path, Query, State};
use axum::response::Response;
use living_world_protocol::EventSeq;
use serde::Deserialize;

use super::session::{self, Joined};
use crate::app::AppState;
use crate::world::WorldError;

/// 쿼리 `?resume_from=seq` (첫 메시지 `resume` 의 대안).
#[derive(Debug, Deserialize)]
pub(super) struct ResumeQuery {
    resume_from: Option<u64>,
}

pub(super) async fn subscribe(
    State(app): State<AppState>,
    Path(world_id): Path<String>,
    Query(query): Query<ResumeQuery>,
    upgrade: WebSocketUpgrade,
) -> Result<Response, WorldError> {
    let store = app.world(&world_id)?.clone();
    let clock = app.clock();
    let battles = app.battles().clone();
    let shutdown = app.shutdown_signal();
    let resume = query.resume_from.map(EventSeq);
    Ok(upgrade.on_upgrade(move |socket| {
        session::run(
            socket,
            Joined {
                world_id,
                store,
                clock,
                battles,
            },
            shutdown,
            resume,
        )
    }))
}
