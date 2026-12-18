//! `GET /worlds/{world_id}/allocation_preview` (읽기 전용).

use axum::Json;
use axum::extract::{Path, State};
use living_world_protocol::AllocationPreview;

use crate::app::AppState;
use crate::world::errors::WorldError;
use crate::world::roster::{Player, Seat};
use crate::world::usecase;

pub(in crate::world) async fn allocation_preview(
    State(app): State<AppState>,
    Path(world_id): Path<String>,
    player: Player,
) -> Result<Json<AllocationPreview>, WorldError> {
    let store = app.world(&world_id)?;
    Ok(Json(
        usecase::allocation_preview(Seat::new(store, &player)).await?,
    ))
}
