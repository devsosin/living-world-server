//! `GET /characters/{id}/battles`, `GET /battles/{battle_id}/replay` (읽기 전용, `/api` 아래에도 같은 경로).

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderName, HeaderValue, header};
use axum::response::{IntoResponse, Response};
use living_world_protocol::{BattleRecordList, BattleRecordQuery};
use living_world_rules::battle::constants::RULE_VERSION;

use crate::app::AppState;
use crate::battle::usecase::{list_records, replay_body};
use crate::world::{DEV_WORLD_ID, Player, WorldError};

const RULE_VERSION_HEADER: HeaderName = HeaderName::from_static("x-rule-version");
const FORMAT_VERSION_HEADER: HeaderName = HeaderName::from_static("x-format-version");
const CURRENT_RULE_HEADER: HeaderName = HeaderName::from_static("x-current-rule-version");
const OUTDATED_HEADER: HeaderName = HeaderName::from_static("x-rule-outdated");

pub(in crate::battle) async fn battles(
    State(app): State<AppState>,
    Path(character_id): Path<u64>,
    player: Player,
    Query(query): Query<BattleRecordQuery>,
) -> Result<Json<BattleRecordList>, WorldError> {
    let store = app.world(DEV_WORLD_ID)?;
    let list = list_records(
        DEV_WORLD_ID,
        store,
        &player,
        app.records().as_ref(),
        character_id,
        query,
    )
    .await?;
    Ok(Json(list))
}

pub(in crate::battle) async fn replay(
    State(app): State<AppState>,
    Path(battle_id): Path<u64>,
    player: Player,
) -> Result<Response, WorldError> {
    let store = app.world(DEV_WORLD_ID)?;
    let body = replay_body(
        DEV_WORLD_ID,
        store,
        &player,
        app.records().as_ref(),
        battle_id,
    )
    .await?;
    let headers = [
        (
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/octet-stream"),
        ),
        // 저장된 기록은 바뀌지 않는다.
        (
            header::CACHE_CONTROL,
            HeaderValue::from_static("private, max-age=31536000, immutable"),
        ),
        (RULE_VERSION_HEADER, HeaderValue::from(body.rule_version)),
        (
            FORMAT_VERSION_HEADER,
            HeaderValue::from(body.format_version),
        ),
        (CURRENT_RULE_HEADER, HeaderValue::from(RULE_VERSION)),
        (
            OUTDATED_HEADER,
            HeaderValue::from_static(if body.rule_outdated { "true" } else { "false" }),
        ),
    ];
    Ok((headers, body.payload).into_response())
}
