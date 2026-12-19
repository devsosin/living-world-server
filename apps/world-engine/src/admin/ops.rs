//! 운영 조작 (SRV-78, D-194): 월드 일시정지·재개, 세계 사건 취소, 감사 기록과 이벤트 로그 조회.
//! 바꾸는 조작은 모두 감사 기록(`admin_audit`)을 남긴다: 일시정지·재개는 상태 변경과 같은 트랜잭션으로, 사건 취소는 상태가
//! 월드 액터에 있어 먼저 기록한 뒤 취소한다 (취소가 경합으로 실패하면 기록에는 시도만 남는다).

use axum::Json;
use axum::extract::{Path, Query, State};
use living_world_domain::event::EventState;
use living_world_domain::ids::EventId;
use living_world_protocol::EventKind;
use living_world_storage::{
    AuditEntry, AuditQuery, EVENT_CANCEL_ACTION, LogCursor, LogEntry, LogQuery, PAGE_MAX,
};
use serde::Deserialize;
use serde_json::{Value, json};

use super::AdminError;
use crate::app::AppState;
use crate::world::{DEV_WORLD_ID, cancel_world_event, pause_world, resume_world};

/// 목록의 기본 줄 수.
const PAGE_DEFAULT: u32 = 50;
/// 사유 글자 수 상한.
const REASON_MAX_CHARS: usize = 200;

/// 조작 사유 (선택). 감사 기록 `detail.reason` 에 남는다.
#[derive(Debug, Default, Deserialize)]
pub(super) struct ReasonBody {
    #[serde(default)]
    reason: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(super) struct AuditParams {
    limit: Option<u32>,
    before_id: Option<u64>,
    action: Option<String>,
    character_id: Option<u64>,
    from_ms: Option<u64>,
    to_ms: Option<u64>,
}

#[derive(Debug, Deserialize)]
pub(super) struct LogParams {
    limit: Option<u32>,
    /// 이전 쪽 응답의 `next_before` 를 그대로.
    before: Option<String>,
    character_id: Option<u64>,
    kind: Option<String>,
    from_ms: Option<u64>,
    to_ms: Option<u64>,
}

/// `GET /admin/world`: 일시정지 여부와 시계.
pub(super) async fn status(State(app): State<AppState>) -> Result<Json<Value>, AdminError> {
    let reading = app.clock().now();
    let paused = app
        .world(DEV_WORLD_ID)
        .map_err(|_| AdminError::Unavailable)?
        .run(|state| state.paused)
        .await
        .map_err(|_| AdminError::Unavailable)?;
    let changed_at_ms = app
        .ops()
        .pause_state(DEV_WORLD_ID)
        .await
        .map_err(|error| unavailable(&error))?
        .filter(|state| state.paused == paused)
        .map(|state| state.changed_at_ms);
    Ok(Json(json!({
        "paused": paused,
        "changed_at_ms": changed_at_ms,
        "game_time": reading.game_time.0,
        "time_scale": reading.time_scale,
        "server_time_ms": reading.server_time_ms,
    })))
}

/// `POST /admin/world/pause`: 월드를 멈춘다. 이미 멈춰 있으면 409.
pub(super) async fn pause(
    State(app): State<AppState>,
    body: Option<Json<ReasonBody>>,
) -> Result<Json<Value>, AdminError> {
    set_paused(&app, true, body).await
}

/// `POST /admin/world/resume`: 멈춘 자리에서 다시 흐르게 한다 (멈춘 시간은 따라잡지 않는다). 멈춰 있지 않으면 409.
pub(super) async fn resume(
    State(app): State<AppState>,
    body: Option<Json<ReasonBody>>,
) -> Result<Json<Value>, AdminError> {
    set_paused(&app, false, body).await
}

async fn set_paused(
    app: &AppState,
    paused: bool,
    body: Option<Json<ReasonBody>>,
) -> Result<Json<Value>, AdminError> {
    let reason = reason_of(body)?;
    let now_ms = app.clock().now().server_time_ms;
    let world = app
        .world(DEV_WORLD_ID)
        .map_err(|_| AdminError::Unavailable)?;
    // 영속 상태(와 감사)를 먼저 쓴다: 월드에 반영하기 전에 죽어도 재시작이 같은 상태로 시작한다.
    let changed = app
        .ops()
        .set_paused(DEV_WORLD_ID, paused, now_ms, reason.as_deref())
        .await
        .map_err(|error| unavailable(&error))?;
    if !changed {
        return Err(AdminError::Conflict(if paused {
            "already_paused"
        } else {
            "not_paused"
        }));
    }
    let clock = app.clock();
    world
        .run(move |state| {
            if paused {
                pause_world(state, clock.as_ref());
            } else {
                resume_world(state, clock.as_ref());
            }
        })
        .await
        .map_err(|_| AdminError::Unavailable)?;
    world.wake();
    tracing::info!(paused, "월드 일시정지 상태를 바꿨다");
    Ok(Json(json!({ "paused": paused, "changed_at_ms": now_ms })))
}

/// `POST /admin/events/{id}/cancel`: 끝나지 않은 세계 사건을 결과 없이 거둔다. 없으면 404, 이미 끝났으면 409.
pub(super) async fn cancel_event(
    State(app): State<AppState>,
    Path(id): Path<String>,
    body: Option<Json<ReasonBody>>,
) -> Result<Json<Value>, AdminError> {
    let reason = reason_of(body)?;
    let event_id = EventId::new(id);
    let world = app
        .world(DEV_WORLD_ID)
        .map_err(|_| AdminError::Unavailable)?;
    let lookup = event_id.clone();
    let found = world
        .run(move |state| {
            state.politics.event(&lookup).map(|event| {
                (
                    event.state,
                    event.template.0.clone(),
                    event.region.0.clone(),
                )
            })
        })
        .await
        .map_err(|_| AdminError::Unavailable)?;
    let (previous, template, region) = found.ok_or(AdminError::NotFound)?;
    if previous.is_terminal() {
        return Err(AdminError::Conflict("already_ended"));
    }
    let clock = app.clock().now();
    app.ops()
        .record_audit(
            DEV_WORLD_ID,
            clock.server_time_ms,
            EVENT_CANCEL_ACTION,
            &event_id.0,
            &json!({
                "reason": reason,
                "previous_state": state_name(previous),
                "template": template,
                "region": region,
            }),
        )
        .await
        .map_err(|error| unavailable(&error))?;
    let target = event_id.clone();
    world
        .run(move |state| cancel_world_event(state, &target, clock.game_time))
        .await
        .map_err(|_| AdminError::Unavailable)?
        .map_err(|_| AdminError::Conflict("already_ended"))?;
    world.wake();
    tracing::info!(event = %event_id.0, "세계 사건을 취소했다");
    Ok(Json(json!({
        "event_id": event_id.0,
        "previous_state": state_name(previous),
        "state": state_name(EventState::Cancelled),
    })))
}

/// `GET /admin/audit`: 감사 기록 (최신 순). `before_id` 로 이전 쪽, `action`·`character_id`·`from_ms`·`to_ms` 로 거른다.
pub(super) async fn audit(
    State(app): State<AppState>,
    Query(params): Query<AuditParams>,
) -> Result<Json<Value>, AdminError> {
    check_range(params.from_ms, params.to_ms)?;
    let limit = page_limit(params.limit);
    let query = AuditQuery {
        before_id: params.before_id,
        limit,
        action: params.action,
        character_id: params.character_id,
        from_ms: params.from_ms,
        to_ms: params.to_ms,
    };
    let entries = app
        .ops()
        .audit_page(DEV_WORLD_ID, &query)
        .await
        .map_err(|error| unavailable(&error))?;
    let next_before_id = full_page(&entries, limit).then(|| entries.last().map(|e| e.id));
    Ok(Json(json!({
        "entries": entries.iter().map(audit_json).collect::<Vec<_>>(),
        "next_before_id": next_before_id.flatten(),
    })))
}

/// `GET /admin/logs`: 확정 이벤트 로그 (최신 순, 캐릭터를 가리지 않으면 모든 캐릭터의 기록). `before` 로 이전 쪽.
pub(super) async fn logs(
    State(app): State<AppState>,
    Query(params): Query<LogParams>,
) -> Result<Json<Value>, AdminError> {
    check_range(params.from_ms, params.to_ms)?;
    if let Some(kind) = &params.kind
        && serde_json::from_value::<EventKind>(Value::String(kind.clone())).is_err()
    {
        return Err(AdminError::BadRequest("bad_kind"));
    }
    let before = match params.before.as_deref() {
        None => None,
        Some(text) => Some(parse_cursor(text).ok_or(AdminError::BadRequest("bad_before"))?),
    };
    let limit = page_limit(params.limit);
    let query = LogQuery {
        before,
        limit,
        character_id: params.character_id,
        kind: params.kind,
        from_ms: params.from_ms,
        to_ms: params.to_ms,
    };
    let entries = app
        .ops()
        .event_log(DEV_WORLD_ID, &query)
        .await
        .map_err(|error| unavailable(&error))?;
    let next_before = full_page(&entries, limit)
        .then(|| entries.last().map(|entry| cursor_text(entry.cursor())))
        .flatten();
    Ok(Json(json!({
        "entries": entries.iter().map(log_json).collect::<Vec<_>>(),
        "next_before": next_before,
    })))
}

/// 사유: 앞뒤 공백을 걷고 비어 있으면 없는 것으로 본다.
fn reason_of(body: Option<Json<ReasonBody>>) -> Result<Option<String>, AdminError> {
    let reason = body
        .and_then(|Json(body)| body.reason)
        .map(|reason| reason.trim().to_owned())
        .filter(|reason| !reason.is_empty());
    match reason {
        Some(reason) if reason.chars().count() > REASON_MAX_CHARS => {
            Err(AdminError::BadRequest("bad_reason"))
        }
        other => Ok(other),
    }
}

fn page_limit(requested: Option<u32>) -> u32 {
    requested.unwrap_or(PAGE_DEFAULT).clamp(1, PAGE_MAX)
}

fn check_range(from_ms: Option<u64>, to_ms: Option<u64>) -> Result<(), AdminError> {
    match (from_ms, to_ms) {
        (Some(from), Some(to)) if from >= to => Err(AdminError::BadRequest("bad_range")),
        _ => Ok(()),
    }
}

/// 줄 수가 한도를 채웠으면 다음 쪽이 있을 수 있다.
fn full_page<T>(entries: &[T], limit: u32) -> bool {
    u32::try_from(entries.len()).is_ok_and(|count| count >= limit)
}

fn state_name(state: EventState) -> &'static str {
    match state {
        EventState::Proposed => "proposed",
        EventState::Active => "active",
        EventState::Resolved => "resolved",
        EventState::Expired => "expired",
        EventState::Cancelled => "cancelled",
    }
}

fn cursor_text(cursor: LogCursor) -> String {
    format!("{}:{}:{}", cursor.at_us, cursor.character_id, cursor.seq)
}

/// `<저장 시각 µs>:<캐릭터>:<순번>`. 형식이 틀리면 `None`.
fn parse_cursor(text: &str) -> Option<LogCursor> {
    let mut parts = text.split(':');
    let cursor = LogCursor {
        at_us: parts.next()?.parse().ok()?,
        character_id: parts.next()?.parse().ok()?,
        seq: parts.next()?.parse().ok()?,
    };
    parts.next().is_none().then_some(cursor)
}

fn audit_json(entry: &AuditEntry) -> Value {
    json!({
        "id": entry.id,
        "at_ms": entry.at_ms,
        "action": entry.action,
        "subject": entry.subject,
        "detail": entry.detail,
    })
}

fn log_json(entry: &LogEntry) -> Value {
    let event = &entry.event;
    json!({
        "character_id": entry.character_id,
        "seq": event.seq.0,
        "at_ms": entry.at_us / 1_000,
        "kind": event.body.kind(),
        "text": event.text,
        "state_version": event.state_version.0,
        "body": event.body,
    })
}

fn unavailable(error: &living_world_storage::StorageError) -> AdminError {
    tracing::error!(%error, "운영 기록을 읽고 쓰지 못했다");
    AdminError::Unavailable
}
