//! 계정과 세션 (D-182 A 게스트 우선, D-183): 첫 방문에 익명 계정과 복구 코드를 만들고, 30일 슬라이딩 세션 토큰으로 요청한다.
//! 개인정보를 받지 않는다. 이메일·소셜은 같은 `AccountId` 에 나중에 연결한다 (이 모듈은 로그인 방식을 `AccountId` 뒤에 숨긴다).
//!
//! | 경로 | 뜻 |
//! |---|---|
//! | `POST /auth/guest` | 계정·세션·복구 코드 발급 (IP 당 시도 제한) |
//! | `POST /auth/recover` | 복구 코드로 같은 계정의 새 세션 (IP 당 시도 제한) |
//! | `POST /auth/logout` | 이 세션 닫기 |
//!
//! 월드 경로는 `Authorization: Bearer` 가 있으면 그 계정의 캐릭터만, 없으면 소유 없는 캐릭터만(단일 플레이어 계약) 만진다.

mod accounts;
mod client_ip;
mod constants;
mod credentials;
mod handler;
mod limiter;
mod resolver;

use axum::Router;
use axum::routing::post;

use crate::app::AppState;

pub use accounts::Accounts;
pub(crate) use accounts::unauthenticated;
pub use client_ip::{ClientIp, ClientIpSource};
pub use resolver::offered_protocol;

/// 경로 표.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/auth/guest", post(handler::guest))
        .route("/auth/recover", post(handler::recover))
        .route("/auth/logout", post(handler::logout))
}
