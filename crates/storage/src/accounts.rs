//! 계정·세션 저장 모델 (D-182 A: 게스트 우선). 토큰·코드의 평문은 이 crate 에 오지 않는다: 호출한 쪽이 해시만 넘긴다.

use living_world_domain::ids::AccountId;

/// 세션 토큰의 SHA-256. 토큰은 무작위 256비트라 빠른 해시로도 되돌릴 수 없다.
pub type TokenHash = [u8; 32];

/// 새로 여는 세션.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewSession {
    pub token_hash: TokenHash,
    pub expires_at_ms: u64,
}

/// 새 계정: 복구 코드(앞부분 `recovery_lookup` 과 비밀 부분의 느린 해시)와 첫 세션.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewAccount {
    pub id: AccountId,
    pub recovery_lookup: String,
    /// 비밀 부분의 PHC 문자열 (솔트·비용 포함).
    pub recovery_hash: String,
    pub session: NewSession,
}

/// 만료되지 않은 세션 한 건.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionRecord {
    pub account: AccountId,
    pub last_used_ms: u64,
    pub expires_at_ms: u64,
}

/// 복구 코드 앞부분으로 찾은 계정과 비밀 부분의 해시.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryRecord {
    pub account: AccountId,
    pub hash: String,
}
