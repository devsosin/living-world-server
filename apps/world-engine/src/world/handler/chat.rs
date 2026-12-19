//! 채팅 경로 (D-192·D-193 A, SRV-133): `POST|GET /worlds/{id}/chat`, `GET|POST /worlds/{id}/blocks`, `DELETE /worlds/{id}/blocks/{character_id}`,
//! `POST /worlds/{id}/reports`. 차단·신고는 저장소에 먼저 쓰고 월드의 장부에 반영한다 (재시작해도 남는다).
//! 신고는 기록만 한다: 처리는 운영자가 관리자 경로(`/admin/chat/*`)로 한다.

use axum::Json;
use axum::extract::rejection::{JsonRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use living_world_protocol::{
    BlockList, BlockRequest, ChatHistory, ChatHistoryQuery, ChatSendRequest, ChatSent,
    ReportAccepted, ReportRequest,
};

use crate::app::AppState;
use crate::world::errors::WorldError;
use crate::world::roster::{Player, Seat};
use crate::world::usecase;

pub(in crate::world) async fn send(
    State(app): State<AppState>,
    Path(world_id): Path<String>,
    player: Player,
    body: Result<Json<ChatSendRequest>, JsonRejection>,
) -> Result<Json<ChatSent>, WorldError> {
    let store = app.world(&world_id)?;
    let Json(request) = match body {
        Ok(body) => body,
        Err(rejection) => return Err(usecase::malformed(store, rejection.body_text()).await),
    };
    let now = app.clock().now();
    Seat::new(store, &player)
        .run(move |state| usecase::chat_send(state, now, request))
        .await?
        .map(Json)
}

pub(in crate::world) async fn history(
    State(app): State<AppState>,
    Path(world_id): Path<String>,
    player: Player,
    query: Result<Query<ChatHistoryQuery>, QueryRejection>,
) -> Result<Json<ChatHistory>, WorldError> {
    let store = app.world(&world_id)?;
    let query = match query {
        Ok(Query(query)) => query,
        Err(rejection) => return Err(usecase::malformed(store, rejection.body_text()).await),
    };
    let now = app.clock().now();
    Seat::new(store, &player)
        .run(move |state| usecase::chat_history(state, now, &query))
        .await
        .map(Json)
}

pub(in crate::world) async fn blocks(
    State(app): State<AppState>,
    Path(world_id): Path<String>,
    player: Player,
) -> Result<Json<BlockList>, WorldError> {
    let store = app.world(&world_id)?;
    let blocked = Seat::new(store, &player)
        .run(|state| usecase::blocked_list(state))
        .await?;
    Ok(Json(BlockList { blocked }))
}

/// 차단 (멱등: 이미 차단했어도 같은 응답).
pub(in crate::world) async fn block(
    State(app): State<AppState>,
    Path(world_id): Path<String>,
    player: Player,
    body: Result<Json<BlockRequest>, JsonRejection>,
) -> Result<Json<BlockList>, WorldError> {
    let store = app.world(&world_id)?;
    let Json(request) = match body {
        Ok(body) => body,
        Err(rejection) => return Err(usecase::malformed(store, rejection.body_text()).await),
    };
    let seat = Seat::new(store, &player);
    let target = request.character_id;
    let account = seat
        .run(move |state| usecase::blocker(state, Some(target)))
        .await??;
    app.chat_store()
        .add_chat_block(
            &world_id,
            &account,
            target,
            app.clock().now().server_time_ms,
        )
        .await
        .map_err(|error| storage_down(&error))?;
    let blocked = seat
        .run(move |state| {
            state.chat.block(account, target);
            usecase::blocked_list(state)
        })
        .await?;
    Ok(Json(BlockList { blocked }))
}

/// 차단 해제 (멱등).
pub(in crate::world) async fn unblock(
    State(app): State<AppState>,
    Path((world_id, target)): Path<(String, u64)>,
    player: Player,
) -> Result<Json<BlockList>, WorldError> {
    let store = app.world(&world_id)?;
    let seat = Seat::new(store, &player);
    let account = seat.run(|state| usecase::blocker(state, None)).await??;
    app.chat_store()
        .remove_chat_block(&world_id, &account, target)
        .await
        .map_err(|error| storage_down(&error))?;
    let blocked = seat
        .run(move |state| {
            state.chat.unblock(&account, target);
            usecase::blocked_list(state)
        })
        .await?;
    Ok(Json(BlockList { blocked }))
}

/// 신고: 기록만 한다. 같은 글을 되풀이해 신고하면 처음 번호를 돌려준다.
pub(in crate::world) async fn report(
    State(app): State<AppState>,
    Path(world_id): Path<String>,
    player: Player,
    body: Result<Json<ReportRequest>, JsonRejection>,
) -> Result<Json<ReportAccepted>, WorldError> {
    let store = app.world(&world_id)?;
    let Json(request) = match body {
        Ok(body) => body,
        Err(rejection) => return Err(usecase::malformed(store, rejection.body_text()).await),
    };
    let now = app.clock().now();
    let record = Seat::new(store, &player)
        .run(move |state| usecase::report_of(state, now, &request))
        .await??;
    let report_id = app
        .chat_store()
        .add_chat_report(&world_id, record, now.server_time_ms)
        .await
        .map_err(|error| storage_down(&error))?;
    Ok(Json(ReportAccepted { report_id }))
}

fn storage_down(error: &living_world_storage::StorageError) -> WorldError {
    tracing::error!(%error, "채팅 기록을 저장하지 못했다");
    WorldError::Unavailable
}
