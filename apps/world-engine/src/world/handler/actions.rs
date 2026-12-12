//! `POST /worlds/{world_id}/actions`.

use axum::Json;
use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use living_world_protocol::{ActionRequest, ActionResponse};

use crate::app::AppState;
use crate::world::errors::WorldError;
use crate::world::usecase;

pub(in crate::world) async fn actions(
    State(app): State<AppState>,
    Path(world_id): Path<String>,
    body: Result<Json<ActionRequest>, JsonRejection>,
) -> Result<Json<ActionResponse>, WorldError> {
    let store = app.world(&world_id)?;
    let request = match body {
        Ok(Json(request)) => request,
        Err(rejection) => return Err(usecase::malformed(store, rejection.body_text()).await),
    };
    let accepted = usecase::act(store, app.clock(), request).await?;
    Ok(Json(ActionResponse::Accepted(accepted)))
}
