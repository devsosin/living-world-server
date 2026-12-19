//! 요청 → 요청자와 캐릭터 선택. 세션 토큰을 계정으로 바꾸는 일(`SessionResolver`)의 계정 구현은 `auth` 모듈이다 (D-182).
//! `LegacySessions` 는 세션을 보지 않는 단일 플레이어 계약이다 (시험·서버 안쪽 호출).

use std::fmt::Debug;

use async_trait::async_trait;
use axum::extract::FromRequestParts;
use axum::http::HeaderMap;
use axum::http::request::Parts;
use living_world_protocol::{ErrorCode, StateVersion};

use super::Caller;
use crate::app::AppState;
use crate::world::errors::WorldError;

/// 캐릭터를 고르는 헤더 (생략하면 요청자의 첫 캐릭터). WebSocket 은 쿼리 `character_id` 가 같은 뜻이다.
pub const CHARACTER_HEADER: &str = "x-character-id";

/// 요청 헤더에서 요청자를 알아낸다.
#[async_trait]
pub trait SessionResolver: Send + Sync + Debug {
    /// 세션이 없으면 `Caller::Legacy`, 있으면 그 계정.
    ///
    /// # Errors
    /// 세션이 있으나 올바르지 않을 때 (거절 응답).
    async fn resolve(&self, headers: &HeaderMap) -> Result<Caller, WorldError>;
}

/// 세션 없는 단일 플레이어 계약: 모든 요청이 `Caller::Legacy`.
#[derive(Debug, Default)]
pub struct LegacySessions;

#[async_trait]
impl SessionResolver for LegacySessions {
    async fn resolve(&self, _headers: &HeaderMap) -> Result<Caller, WorldError> {
        Ok(Caller::Legacy)
    }
}

/// 요청을 보낸 쪽과 고른 캐릭터. 월드 요청 핸들러가 받아 `WorldStore::run_for` 에 넘긴다.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Player {
    pub caller: Caller,
    pub character: Option<u64>,
}

impl Player {
    /// 세션 없는 단일 플레이어 요청자 (캐릭터는 소유 없는 첫 캐릭터).
    pub fn legacy() -> Player {
        Player {
            caller: Caller::Legacy,
            character: None,
        }
    }

    /// 헤더에서 읽는다. 캐릭터 번호가 숫자가 아니면 거절한다.
    ///
    /// # Errors
    /// 세션이 올바르지 않거나 캐릭터 헤더가 숫자가 아닐 때.
    pub async fn from_headers(
        sessions: &dyn SessionResolver,
        headers: &HeaderMap,
    ) -> Result<Player, WorldError> {
        let caller = sessions.resolve(headers).await?;
        let character = headers
            .get(CHARACTER_HEADER)
            .map(|value| parse_character(value.to_str().unwrap_or_default()))
            .transpose()?;
        Ok(Player { caller, character })
    }
}

impl FromRequestParts<AppState> for Player {
    type Rejection = WorldError;

    async fn from_request_parts(parts: &mut Parts, app: &AppState) -> Result<Player, WorldError> {
        Player::from_headers(app.sessions(), &parts.headers).await
    }
}

/// 캐릭터 번호 문자열을 읽는다 (헤더·쿼리 공통).
///
/// # Errors
/// 숫자가 아니면 `INVALID_ACTION`.
pub fn parse_character(text: &str) -> Result<u64, WorldError> {
    text.parse().map_err(|_| {
        WorldError::rejected(
            ErrorCode::InvalidAction,
            "캐릭터 번호가 올바르지 않다",
            StateVersion(0),
        )
    })
}
