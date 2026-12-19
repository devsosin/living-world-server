//! 계정·세션 계약 (D-182 A 게스트 우선, D-183): 첫 방문에 익명 계정과 복구 코드를 만들고, 세션 토큰으로 요청한다.
//! 개인정보는 없다. 토큰·코드는 `Secret` 이라 `Debug` 로 찍어도 값이 나오지 않는다.

use std::fmt::{self, Debug, Formatter};

use living_world_domain::ids::AccountId;
use serde::{Deserialize, Serialize};

/// 비밀 문자열 (세션 토큰, 복구 코드). JSON 에서는 그냥 문자열이고, `Debug` 는 값을 숨긴다.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Secret(String);

impl Secret {
    pub fn new(value: String) -> Secret {
        Secret(value)
    }

    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl Debug for Secret {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(<숨김>)")
    }
}

/// `POST /auth/guest` 응답 (201). 복구 코드는 이 응답에서만 보인다: 서버는 해시만 둔다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GuestAccount {
    pub account_id: AccountId,
    /// 이후 요청의 `Authorization: Bearer <session_token>`.
    pub session_token: Secret,
    /// 세션 만료 시각 (서버 Unix ms). 쓰는 동안 밀린다 (30일 슬라이딩).
    pub expires_at_ms: u64,
    /// 기기를 잃었을 때 계정을 되찾는 긴 무작위 코드 (사람이 옮겨 적기 쉬운 `XXXXX-XXXXX-…` 꼴).
    pub recovery_code: Secret,
}

/// `POST /auth/recover` 요청.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecoverRequest {
    /// 대소문자·하이픈·공백은 무시한다.
    pub recovery_code: Secret,
}

/// `POST /auth/recover` 응답: 같은 계정의 새 세션 (복구 코드는 그대로 유효하다).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionGrant {
    pub account_id: AccountId,
    pub session_token: Secret,
    pub expires_at_ms: u64,
}

#[cfg(test)]
mod tests;
