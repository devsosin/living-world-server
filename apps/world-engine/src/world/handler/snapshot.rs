//! `GET /worlds/{world_id}/snapshot`.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::HeaderMap;
use living_world_protocol::Snapshot;

use crate::app::AppState;
use crate::world::errors::WorldError;
use crate::world::roster::{Player, Seat};
use crate::world::usecase::{self, CatalogDelivery};

/// 클라이언트가 가진 카탈로그 번들 해시 (없거나 `none` 이면 인라인, design/30 4절).
const CATALOG_VERSION_HEADER: &str = "x-catalog-version";

pub(in crate::world) async fn snapshot(
    State(app): State<AppState>,
    Path(world_id): Path<String>,
    player: Player,
    headers: HeaderMap,
) -> Result<Json<Snapshot>, WorldError> {
    let store = app.world(&world_id)?;
    let delivery = delivery_of(&headers);
    let seat = Seat::new(store, &player);
    Ok(Json(usecase::snapshot(&seat, app.clock(), delivery).await?))
}

fn delivery_of(headers: &HeaderMap) -> CatalogDelivery {
    let value = headers
        .get(CATALOG_VERSION_HEADER)
        .and_then(|value| value.to_str().ok());
    CatalogDelivery::from_client_version(value)
}
