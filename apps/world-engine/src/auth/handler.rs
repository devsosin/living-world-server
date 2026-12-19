//! `/auth/*` 핸들러. 얇게: 주소·본문을 읽어 `Accounts` 에 넘긴다.

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use living_world_protocol::{GuestAccount, RecoverRequest, SessionGrant};

use super::accounts::unauthenticated;
use super::client_ip::ClientIp;
use crate::admin::bearer;
use crate::app::AppState;
use crate::world::WorldError;

/// `POST /auth/guest`: 201 + 계정·세션·복구 코드 (복구 코드는 이 응답에서만).
pub(super) async fn guest(
    State(app): State<AppState>,
    ip: ClientIp,
) -> Result<(StatusCode, Json<GuestAccount>), WorldError> {
    Ok((
        StatusCode::CREATED,
        Json(app.accounts().create_guest(ip).await?),
    ))
}

/// `POST /auth/recover`: 복구 코드로 같은 계정의 새 세션.
pub(super) async fn recover(
    State(app): State<AppState>,
    ip: ClientIp,
    Json(request): Json<RecoverRequest>,
) -> Result<Json<SessionGrant>, WorldError> {
    Ok(Json(
        app.accounts().recover(ip, &request.recovery_code).await?,
    ))
}

/// `POST /auth/logout`: 이 세션만 닫는다 (204).
pub(super) async fn logout(
    State(app): State<AppState>,
    headers: HeaderMap,
) -> Result<StatusCode, WorldError> {
    let token = bearer(&headers).ok_or_else(unauthenticated)?;
    app.accounts().sign_out(token).await?;
    Ok(StatusCode::NO_CONTENT)
}
