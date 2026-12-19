//! `SessionResolver` 의 계정 구현 (D-182): `Authorization: Bearer <세션 토큰>` 이 있으면 그 계정, 없으면 세션 없는 호출자(`Legacy`).
//! 있는데 틀린 토큰은 `Legacy` 로 봐주지 않고 거절한다: 만료된 세션이 소유 없는 캐릭터를 건드리게 두지 않는다.
//! 브라우저 WebSocket 은 헤더를 못 붙이므로 `Sec-WebSocket-Protocol: bearer.<토큰>` 도 같은 뜻이다
//! (URL 에 토큰을 넣으면 접속 기록에 남는다).

use async_trait::async_trait;
use axum::http::HeaderMap;
use axum::http::header::SEC_WEBSOCKET_PROTOCOL;

use super::accounts::Accounts;
use crate::admin::bearer;
use crate::world::{Caller, SessionResolver, WorldError};

/// WebSocket 하위 프로토콜 접두: `bearer.<토큰>`.
const WS_PREFIX: &str = "bearer.";

#[async_trait]
impl SessionResolver for Accounts {
    async fn resolve(&self, headers: &HeaderMap) -> Result<Caller, WorldError> {
        match token(headers) {
            None => Ok(Caller::Legacy),
            Some(token) => self.authenticate(token).await.map(Caller::Account),
        }
    }
}

/// 요청이 내민 세션 토큰 (헤더 또는 WebSocket 하위 프로토콜).
fn token(headers: &HeaderMap) -> Option<&str> {
    bearer(headers)
        .or_else(|| offered_protocol(headers).and_then(|entry| entry.strip_prefix(WS_PREFIX)))
}

/// 클라이언트가 내민 `bearer.<토큰>` 하위 프로토콜. 서버는 업그레이드 응답에서 이 값을 그대로 골라 돌려줘야 브라우저가 연결을 받아들인다.
pub fn offered_protocol(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(SEC_WEBSOCKET_PROTOCOL)?
        .to_str()
        .ok()?
        .split(',')
        .map(str::trim)
        .find(|entry| entry.starts_with(WS_PREFIX))
}
