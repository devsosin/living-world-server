//! 거절 본문.

use serde::{Deserialize, Serialize};

use super::code::ErrorCode;
use crate::version::StateVersion;

/// 거절 응답 본문: `{status: "rejected", code, message, state_version}`.
/// `status` 는 [`ActionResponse`](crate::ActionResponse) 의 태그가 붙인다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApiError {
    pub code: ErrorCode,
    /// 사람이 읽는 설명 (서버 템플릿 문자열).
    pub message: String,
    /// 거절 시점의 최신 `state_version`.
    pub state_version: StateVersion,
}

impl ApiError {
    /// 이 오류가 돌려줄 HTTP 상태 코드.
    pub fn http_status(&self) -> u16 {
        self.code.http_status()
    }
}
