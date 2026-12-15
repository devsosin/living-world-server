//! `GET /codex`, `GET /codex/{table}?since=` (`/api` 아래에도 같은 경로, 읽기 전용).
//! 응답은 캐릭터가 발견한 항목뿐이고 `ETag` 는 `catalog_version`·`codex_rev`(·표)로 만든다. `If-None-Match` 가 같으면 304.

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use living_world_protocol::CodexQuery;
use serde::Serialize;

use crate::app::AppState;
use crate::world::DEV_WORLD_ID;
use crate::world::errors::WorldError;
use crate::world::usecase;

pub(in crate::world) async fn index(
    State(app): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, WorldError> {
    let store = app.world(DEV_WORLD_ID)?;
    let view = store.run(|state| usecase::codex_index(state)).await?;
    let tag = format!("\"{}-{}\"", view.catalog_version, view.codex_rev);
    Ok(respond(&headers, &tag, &view))
}

pub(in crate::world) async fn table(
    State(app): State<AppState>,
    Path(table): Path<String>,
    Query(query): Query<CodexQuery>,
    headers: HeaderMap,
) -> Result<Response, WorldError> {
    let store = app.world(DEV_WORLD_ID)?;
    let name = table.clone();
    let view = store
        .run(move |state| usecase::codex_table(state, &name, query.since))
        .await?
        .ok_or(WorldError::NotFound(table))?;
    let tag = format!(
        "\"{}-{}-{}-{}\"",
        view.table,
        view.catalog_version,
        view.codex_rev,
        query.since.unwrap_or(0)
    );
    Ok(respond(&headers, &tag, &view))
}

/// `ETag` 를 붙여 돌려주거나, 클라이언트가 이미 가졌으면 본문 없이 304.
fn respond(headers: &HeaderMap, tag: &str, body: &impl Serialize) -> Response {
    let Ok(etag) = HeaderValue::from_str(tag) else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    // 도감은 캐릭터마다 다르므로 공유 캐시에 두지 않는다.
    let cache = (header::CACHE_CONTROL, "private, no-cache");
    let matches = headers
        .get(header::IF_NONE_MATCH)
        .is_some_and(|value| value == etag);
    if matches {
        return (StatusCode::NOT_MODIFIED, [(header::ETAG, etag)], [cache]).into_response();
    }
    ([(header::ETAG, etag)], [cache], Json(body)).into_response()
}
