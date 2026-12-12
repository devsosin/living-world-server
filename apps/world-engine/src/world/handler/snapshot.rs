//! `GET /worlds/{world_id}/snapshot`.

use axum::Json;
use axum::extract::{Path, State};
use living_world_protocol::Snapshot;

use crate::app::AppState;
use crate::world::errors::WorldError;
use crate::world::usecase;

pub(in crate::world) async fn snapshot(
    State(app): State<AppState>,
    Path(world_id): Path<String>,
) -> Result<Json<Snapshot>, WorldError> {
    let store = app.world(&world_id)?;
    Ok(Json(usecase::snapshot(store, app.clock()).await?))
}
