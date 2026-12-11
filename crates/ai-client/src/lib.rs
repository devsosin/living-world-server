//! LLM API 어댑터와 응답 스키마. (아직 HTTP 코드 없음)

use living_world_domain::EntityId;
use serde::{Deserialize, Serialize};

/// AI 호출 오류.
#[derive(Debug, thiserror::Error)]
pub enum AiClientError {
    #[error("응답이 스키마와 맞지 않습니다: {0}")]
    InvalidResponse(String),
}

/// AI 가 돌려주는 구조화된 제안의 최소 형태.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Proposal {
    pub target: EntityId,
    pub narrative: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_response_error_displays_reason() {
        let e = AiClientError::InvalidResponse("x".into());
        assert!(e.to_string().contains('x'));
    }
}
