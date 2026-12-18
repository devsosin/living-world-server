//! `GET /worlds/{world_id}/path_preview?x=&y=&mode=` (읽기 전용).

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Path, Query, State};
use living_world_protocol::{PathPreviewQuery, PathPreviewResponse};

use crate::app::AppState;
use crate::world::errors::WorldError;
use crate::world::roster::{Player, Seat};
use crate::world::usecase;

pub(in crate::world) async fn path_preview(
    State(app): State<AppState>,
    Path(world_id): Path<String>,
    player: Player,
    query: Result<Query<PathPreviewQuery>, QueryRejection>,
) -> Result<Json<PathPreviewResponse>, WorldError> {
    let store = app.world(&world_id)?;
    let query = match query {
        Ok(Query(query)) => query,
        Err(rejection) => return Err(usecase::malformed(store, rejection.body_text()).await),
    };
    let preview = usecase::path_preview(Seat::new(store, &player), app.clock(), query).await?;
    Ok(Json(PathPreviewResponse::Ok(preview)))
}
