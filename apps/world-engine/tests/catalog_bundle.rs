//! 카탈로그 번들·장면 그림 이름 (design/30, SRV-147·148): `/catalog/*` 정적 경로, `X-Catalog-Version` 에 따른
//! 스냅샷의 아이템 정의 인라인 여부, `scene.art`·`nearby.entries[].art`.
#![allow(clippy::unwrap_used)]

use std::collections::BTreeSet;
use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::http::{HeaderMap, Request, StatusCode, header};
use http_body_util::BodyExt;
use living_world_domain::time::GameTime;
use serde_json::Value;
use tower::ServiceExt;
use world_engine::AppState;
use world_engine::clock::FrozenClock;

const START: u64 = 63_189_600;
const DAY: u64 = 86_400;

fn app_at(time: u64) -> Router {
    let clock = Arc::new(FrozenClock::new(GameTime(time)));
    world_engine::router(AppState::dev(clock).unwrap())
}

async fn fetch(app: &Router, request: Request<Body>) -> (StatusCode, HeaderMap, Vec<u8>) {
    let response = app.clone().oneshot(request).await.unwrap();
    let (status, headers) = (response.status(), response.headers().clone());
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, headers, bytes.to_vec())
}

async fn snapshot(app: &Router, catalog_version: Option<&str>) -> Value {
    let mut request = Request::get("/worlds/dev/snapshot");
    if let Some(version) = catalog_version {
        request = request.header("X-Catalog-Version", version);
    }
    let (status, _, body) = fetch(app, request.body(Body::empty()).unwrap()).await;
    assert_eq!(status, StatusCode::OK);
    serde_json::from_slice(&body).unwrap()
}

async fn get_file(app: &Router, path: &str) -> (StatusCode, HeaderMap, Vec<u8>) {
    fetch(app, Request::get(path).body(Body::empty()).unwrap()).await
}

#[tokio::test]
async fn a_request_without_the_header_or_with_none_gets_inline_items() {
    let app = app_at(START);
    for version in [None, Some("none"), Some("")] {
        let snap = snapshot(&app, version).await;
        assert!(
            !snap["catalog"]["items"].as_array().unwrap().is_empty(),
            "{version:?}"
        );
    }
}

#[tokio::test]
async fn a_request_with_a_bundle_hash_gets_no_inline_items_but_the_version() {
    let app = app_at(START);
    let inline = snapshot(&app, None).await;
    let version = inline["catalog_version"].as_str().unwrap().to_owned();
    assert_eq!(version.len(), 12);
    let bundled = snapshot(&app, Some(&version)).await;
    assert!(bundled["catalog"].get("items").is_none());
    assert_eq!(bundled["catalog_version"], version.as_str());
    // 아이템 정의만 빠지고 서버 계산값과 나머지 정의는 그대로다.
    assert!(!bundled["catalog"]["skills"].is_null());
    assert_eq!(
        bundled["character"]["effective_stats"],
        inline["character"]["effective_stats"]
    );
    assert_eq!(
        bundled["character"]["inventory"],
        inline["character"]["inventory"]
    );
}

#[tokio::test]
async fn the_bundle_files_are_served_with_the_right_cache_headers() {
    let app = app_at(START);
    let (status, headers, body) = get_file(&app, "/catalog/index.json").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers[header::CACHE_CONTROL], "no-cache");
    assert_eq!(headers[header::CONTENT_TYPE], "application/json");
    let index: Value = serde_json::from_slice(&body).unwrap();
    let file = index["items"].as_str().unwrap();
    let snap = snapshot(&app, None).await;
    assert_eq!(index["catalog_version"], snap["catalog_version"]);
    assert_eq!(index["protocol_version"], 1);
    assert!(index["rule_version"].is_u64());

    let (status, headers, bundle) = get_file(&app, &format!("/catalog/{file}")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        headers[header::CACHE_CONTROL],
        "public, max-age=31536000, immutable"
    );
    let bundle: Value = serde_json::from_slice(&bundle).unwrap();
    assert_eq!(bundle["items"], snap["catalog"]["items"]);

    // 같은 경로가 `/api` 아래에도 있다 (Vite 프록시).
    assert_eq!(
        get_file(&app, "/api/catalog/index.json").await.0,
        StatusCode::OK
    );
    assert_eq!(
        get_file(&app, "/catalog/items.000000000000.json").await.0,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn the_scene_art_is_stable_within_a_day_and_comes_from_the_table() {
    let morning = snapshot(&app_at(START), None).await;
    let evening = snapshot(&app_at(START + 3600 * 6), None).await;
    let art = morning["scene"]["art"].as_str().unwrap();
    assert!(art.starts_with("scene_"), "{art}");
    // 왕국 안(성문)의 같은 날: 낮 시간대끼리는 같은 그림이다.
    let later = snapshot(&app_at(START + 3600), None).await;
    assert_eq!(later["scene"], morning["scene"]);
    assert!(evening["scene"]["art"].is_string());
}

#[tokio::test]
async fn a_scene_row_with_other_candidates_changes_the_art_over_days() {
    let arts: BTreeSet<String> = {
        let mut set = BTreeSet::new();
        for day in 0..30 {
            let snap = snapshot(&app_at(START + day * DAY), None).await;
            set.insert(snap["scene"]["art"].as_str().unwrap().to_owned());
        }
        set
    };
    assert!(arts.len() >= 2, "{arts:?}");
}
