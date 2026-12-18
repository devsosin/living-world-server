//! `GET /catalog/index.json` 과 `GET /catalog/items.<해시>.json`.

use axum::Router;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;

use crate::app::AppState;
use crate::world::DEV_WORLD_ID;

/// 인덱스 파일 이름.
const INDEX_FILE: &str = "index.json";
/// 해시 이름 파일: 내용이 바뀌면 이름이 바뀌므로 오래 캐시해도 된다.
const IMMUTABLE: &str = "public, max-age=31536000, immutable";
/// 인덱스: 늘 재검증한다.
const REVALIDATE: &str = "no-cache";

/// 경로 표.
pub fn router() -> Router<AppState> {
    Router::new().route("/catalog/{file}", get(file))
}

async fn file(State(app): State<AppState>, Path(name): Path<String>) -> Response {
    let Ok(store) = app.world(DEV_WORLD_ID) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Ok(bundle) = store.run(|state| state.catalog.item_bundle().clone()).await else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    if name == INDEX_FILE {
        json(bundle.index().clone(), REVALIDATE)
    } else if name == bundle.file_name() {
        json(bundle.body().clone(), IMMUTABLE)
    } else {
        StatusCode::NOT_FOUND.into_response()
    }
}

fn json(body: Bytes, cache_control: &'static str) -> Response {
    (
        [
            (
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/json"),
            ),
            (
                header::CACHE_CONTROL,
                HeaderValue::from_static(cache_control),
            ),
        ],
        body,
    )
        .into_response()
}
