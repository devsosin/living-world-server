//! 월드 기능 오류. HTTP 응답으로의 변환은 crate 의 `errors.rs` 한 곳에서 한다.

use living_world_protocol::{ApiError, ErrorCode, StateVersion};
use thiserror::Error;

/// 월드 요청 처리 실패.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum WorldError {
    #[error("월드를 찾을 수 없다: {0}")]
    NotFound(String),
    #[error("요청이 거절됐다: {}", .0.message)]
    Rejected(ApiError),
    #[error("월드 액터가 응답하지 않는다")]
    Unavailable,
}

impl WorldError {
    /// 최신 `state_version` 을 담은 거절.
    pub fn rejected(code: ErrorCode, message: impl Into<String>, version: StateVersion) -> Self {
        WorldError::Rejected(ApiError {
            code,
            message: message.into(),
            state_version: version,
        })
    }
}
