//! 채팅 운영 (D-193 A): 신고 목록, 음소거·채팅 정지의 설정·해제·목록. 신고는 기록만 되고 처리는 운영자가 여기서 수동으로 한다.
//! 설정·해제는 저장소가 감사 기록(`admin_audit`)과 한 트랜잭션으로 쓰고, 월드에 반영하면 당사자에게 시스템 안내가 간다.

use axum::Json;
use axum::extract::{Path, Query, State};
use living_world_protocol::CHAT_REASON_MAX_CHARS;
use living_world_storage::{ChatMute, ChatReport, MuteKind};
use serde::Deserialize;
use serde_json::{Value, json};

use super::AdminError;
use crate::app::AppState;
use crate::world::{DEV_WORLD_ID, apply_chat_mute, lift_chat_mute};

/// 신고 목록의 기본·최대 건수.
const REPORTS_DEFAULT: u32 = 50;
const REPORTS_MAX: u32 = 200;

#[derive(Debug, Deserialize)]
pub(super) struct ReportsQuery {
    limit: Option<u32>,
}

/// 음소거·정지 요청. `duration_seconds` 가 없으면 해제할 때까지다.
#[derive(Debug, Deserialize)]
pub(super) struct MuteRequest {
    #[serde(default = "default_kind")]
    kind: String,
    #[serde(default)]
    duration_seconds: Option<u64>,
    reason: String,
}

fn default_kind() -> String {
    MuteKind::Mute.as_str().to_owned()
}

/// `GET /admin/chat/reports?limit=`: 최신 신고부터.
pub(super) async fn reports(
    State(app): State<AppState>,
    Query(query): Query<ReportsQuery>,
) -> Result<Json<Value>, AdminError> {
    let limit = query.limit.unwrap_or(REPORTS_DEFAULT).clamp(1, REPORTS_MAX);
    let reports = app
        .chat_store()
        .chat_reports(DEV_WORLD_ID, limit)
        .await
        .map_err(|error| unavailable(&error))?;
    Ok(Json(
        json!({ "reports": reports.iter().map(report_json).collect::<Vec<_>>() }),
    ))
}

/// `GET /admin/chat/mutes`: 걸려 있는 음소거·정지 (기간이 지난 것도 해제 전까지 보인다: `active` 로 가른다).
pub(super) async fn mutes(State(app): State<AppState>) -> Result<Json<Value>, AdminError> {
    let now_ms = app.clock().now().server_time_ms;
    let mutes = app
        .chat_store()
        .chat_mutes(DEV_WORLD_ID)
        .await
        .map_err(|error| unavailable(&error))?;
    Ok(Json(json!({
        "mutes": mutes.iter().map(|mute| mute_json(mute, now_ms)).collect::<Vec<_>>(),
    })))
}

/// `PUT /admin/chat/mutes/{character_id}`: 음소거·정지를 건다 (이미 있으면 바꾼다). 없는 캐릭터는 404.
pub(super) async fn set_mute(
    State(app): State<AppState>,
    Path(character_id): Path<u64>,
    Json(request): Json<MuteRequest>,
) -> Result<Json<Value>, AdminError> {
    let kind = MuteKind::parse(&request.kind).ok_or(AdminError::BadRequest("bad_kind"))?;
    let reason = request.reason.trim().to_owned();
    if reason.is_empty() || reason.chars().count() > CHAT_REASON_MAX_CHARS {
        return Err(AdminError::BadRequest("bad_reason"));
    }
    if request.duration_seconds == Some(0) {
        return Err(AdminError::BadRequest("bad_duration"));
    }
    let now_ms = app.clock().now().server_time_ms;
    let mute = ChatMute {
        character_id,
        kind,
        reason,
        since_ms: now_ms,
        until_ms: request
            .duration_seconds
            .map(|seconds| now_ms.saturating_add(seconds.saturating_mul(1_000))),
    };
    let world = app
        .world(DEV_WORLD_ID)
        .map_err(|_| AdminError::Unavailable)?;
    let known = world
        .run(move |state| state.roster.contains(character_id))
        .await
        .map_err(|_| AdminError::Unavailable)?;
    if !known {
        return Err(AdminError::NotFound);
    }
    app.chat_store()
        .set_chat_mute(DEV_WORLD_ID, &mute, now_ms)
        .await
        .map_err(|error| unavailable(&error))?;
    let applied = mute.clone();
    world
        .run(move |state| apply_chat_mute(state, applied, now_ms))
        .await
        .map_err(|_| AdminError::Unavailable)?;
    tracing::info!(character_id, kind = kind.as_str(), "채팅을 제한했다");
    Ok(Json(mute_json(&mute, now_ms)))
}

/// `DELETE /admin/chat/mutes/{character_id}`: 해제한다. 걸려 있지 않았으면 404 (감사 기록에는 시도가 남는다).
pub(super) async fn clear_mute(
    State(app): State<AppState>,
    Path(character_id): Path<u64>,
) -> Result<Json<Value>, AdminError> {
    let now_ms = app.clock().now().server_time_ms;
    let removed = app
        .chat_store()
        .clear_chat_mute(DEV_WORLD_ID, character_id, now_ms)
        .await
        .map_err(|error| unavailable(&error))?;
    app.world(DEV_WORLD_ID)
        .map_err(|_| AdminError::Unavailable)?
        .run(move |state| lift_chat_mute(state, character_id, removed))
        .await
        .map_err(|_| AdminError::Unavailable)?;
    if removed {
        tracing::info!(character_id, "채팅 제한을 풀었다");
        Ok(Json(
            json!({ "character_id": character_id, "removed": true }),
        ))
    } else {
        Err(AdminError::NotFound)
    }
}

fn report_json(entry: &ChatReport) -> Value {
    let report = &entry.report;
    json!({
        "id": entry.id,
        "at_ms": entry.at_ms,
        "reporter": {
            "character_id": report.reporter_character,
            "account_id": report.reporter_account.as_ref().map(|account| &account.0),
        },
        "target_character_id": report.target_character,
        "channel": report.channel,
        "message": {
            "id": report.message_id,
            "text": report.message_text,
            "sent_at_ms": report.message_at_ms,
        },
        "reason": report.reason,
    })
}

fn mute_json(mute: &ChatMute, now_ms: u64) -> Value {
    json!({
        "character_id": mute.character_id,
        "kind": mute.kind.as_str(),
        "reason": mute.reason,
        "since_ms": mute.since_ms,
        "until_ms": mute.until_ms,
        "active": mute.until_ms.is_none_or(|until| until > now_ms),
    })
}

fn unavailable(error: &living_world_storage::StorageError) -> AdminError {
    tracing::error!(%error, "채팅 운영 기록을 읽고 쓰지 못했다");
    AdminError::Unavailable
}
