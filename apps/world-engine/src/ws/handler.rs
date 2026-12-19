//! `GET /worlds/{world_id}/ws` 업그레이드. 월드를 확인한 뒤 연결 하나를 `session` 에 넘긴다.

use axum::extract::ws::WebSocketUpgrade;
use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::response::Response;
use living_world_protocol::EventSeq;
use serde::Deserialize;

use super::session::{self, Joined};
use crate::app::AppState;
use crate::auth::offered_protocol;
use crate::world::{CatalogDelivery, Player, WorldError};

/// 요청 헤더 (브라우저 WebSocket 은 헤더를 못 붙이므로 쿼리 `catalog_version` 이 같은 뜻이다).
const CATALOG_VERSION_HEADER: &str = "x-catalog-version";

/// 쿼리 `?resume_from=seq` (첫 메시지 `resume` 의 대안, design/15 의 `after_seq` 도 같은 뜻).
#[derive(Debug, Deserialize)]
pub(super) struct ResumeQuery {
    #[serde(alias = "after_seq")]
    resume_from: Option<u64>,
    /// 가진 카탈로그 번들 해시 (design/30 4절). 없거나 `none` 이면 스냅샷에 아이템 정의를 싣는다.
    catalog_version: Option<String>,
    /// 따를 캐릭터 (브라우저 WebSocket 은 헤더를 못 붙이므로 쿼리가 `x-character-id` 와 같은 뜻이다).
    character_id: Option<u64>,
}

pub(super) async fn subscribe(
    State(app): State<AppState>,
    Path(world_id): Path<String>,
    Query(query): Query<ResumeQuery>,
    headers: HeaderMap,
    upgrade: WebSocketUpgrade,
) -> Result<Response, WorldError> {
    let mut player = Player::from_headers(app.sessions(), &headers).await?;
    if query.character_id.is_some() {
        player.character = query.character_id;
    }
    let store = app.world(&world_id)?.clone();
    let clock = app.clock();
    let battles = app.battles().clone();
    let shutdown = app.shutdown_signal();
    let resume = query.resume_from.map(EventSeq);
    let client_version = query.catalog_version.as_deref().or_else(|| {
        headers
            .get(CATALOG_VERSION_HEADER)
            .and_then(|value| value.to_str().ok())
    });
    let delivery = CatalogDelivery::from_client_version(client_version);
    // 브라우저는 하위 프로토콜로 세션을 보낸다: 내민 값을 그대로 골라 돌려줘야 연결이 열린다.
    let upgrade = match offered_protocol(&headers) {
        Some(offered) => upgrade.protocols([offered.to_owned()]),
        None => upgrade,
    };
    Ok(upgrade.on_upgrade(move |socket| {
        session::run(
            socket,
            Joined {
                world_id,
                store,
                player,
                clock,
                battles,
            },
            shutdown,
            resume,
            delivery,
        )
    }))
}
