//! LLM API 어댑터, 응답 스키마, AI 모드 설정과 계측. (아직 HTTP 코드 없음)
//!
//! AI 는 제안만 한다. 모드가 `off` 이거나 호출이 실패해도 게임은 규칙·템플릿으로 계속 돈다.

mod config;
mod telemetry;

use living_world_domain::EntityId;
use serde::{Deserialize, Serialize};

pub use config::{
    AI_MODE_KEY, AI_TOKEN_BUDGET_KEY, AiConfig, AiConfigError, BreakerConfig, BudgetConfig,
    PROVIDER_KEY_NAMES,
};
pub use telemetry::{AiTelemetry, CallRecord};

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
