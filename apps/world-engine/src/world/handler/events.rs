//! `GET /worlds/{world_id}/events?limit=&before_seq=` (읽기 전용).

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Path, Query, State};
use living_world_protocol::{EventsPage, EventsQuery};

use crate::app::AppState;
use crate::world::errors::WorldError;
use crate::world::roster::{Player, Seat};
use crate::world::usecase;

pub(in crate::world) async fn events(
    State(app): State<AppState>,
    Path(world_id): Path<String>,
    player: Player,
    query: Result<Query<EventsQuery>, QueryRejection>,
) -> Result<Json<EventsPage>, WorldError> {
    let store = app.world(&world_id)?;
    let query = match query {
        Ok(Query(query)) => query,
        Err(rejection) => return Err(usecase::malformed(store, rejection.body_text()).await),
    };
    Ok(Json(
        usecase::recent_events(Seat::new(store, &player), query).await?,
    ))
}
