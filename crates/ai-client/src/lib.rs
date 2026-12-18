//! LLM API 어댑터(llmapi), AI 제안 계약·검증, AI 모드 설정과 계측.
//!
//! AI 는 제안만 한다: 응답은 스키마로 파싱하고 규칙으로 검증한 뒤에만 엔진이 확정한다.
//! 모드가 `off` 이거나 호출이 실패해도 게임은 규칙·템플릿으로 계속 돈다 (`Fallback`).

mod config;
mod dialogue;
mod gateway;
mod llm;
mod proposal;
mod quest;
mod staging;
mod telemetry;
mod usage;

use living_world_domain::EntityId;
use serde::{Deserialize, Serialize};

pub use config::{
    AI_AUTH_COOLDOWN_SECS_KEY, AI_BREAKER_FAILURES_KEY, AI_BREAKER_OPEN_SECS_KEY,
    AI_BUDGET_SHARES_KEY, AI_BUDGET_USD_KEY, AI_INTERVAL_CHIEF_SECS_KEY,
    AI_INTERVAL_WORLD_SECS_KEY, AI_MAX_CONCURRENT_KEY, AI_MODE_KEY, AI_TIERS_KEY,
    AI_TIMEOUT_INDIVIDUAL_SECS_KEY, AI_TIMEOUT_STRATEGIC_SECS_KEY, AI_TOKEN_BUDGET_KEY, AiConfig,
    AiConfigError, BreakerConfig, BudgetConfig, LLM_CONFIG_KEY, LimitConfig, PRICE_TABLE_KEY,
    PROVIDER_KEY_NAMES, PROVIDERS, REPLAY_DIR_KEY, TIER_PROVIDER_KEYS, provider_key_report,
};
pub use dialogue::{
    DialogueBrief, MAX_DIALOGUE_LINES, MAX_MEMORY_CHARS, PROMPT_DIALOGUE, dialogue_request,
    parse_dialogue_lines, trim_memory,
};
pub use gateway::{AiGateway, Fallback};
pub use llm::{BuildError, MockBehavior, MockLlm, build_client, tier_of};
pub use llmapi::{LlmError, LlmRequest};
pub use proposal::{
    AI_CHIEF_FACTIONS_KEY, Accepted, ChiefBrief, NeighborBrief, OwnBrief, PROMPT_CHIEF,
    PROMPT_WORLD, SeenProposals, ValidationContext, WorldBrief, WorldOption, ai_chief_factions,
    chief_brief, chief_request, decided, parse_body, validate, world_brief, world_request,
};
pub use quest::{
    PROMPT_QUEST, QuestBrief, QuestOptionBrief, QuestPick, parse_quest, quest_request,
};
pub use staging::{
    MAX_STAGING_CHARS, PROMPT_STAGING, StagingBrief, check_staging, parse_staging, staging_request,
};
pub use telemetry::{AiTelemetry, CallRecord};
pub use usage::{day_of, month_of, month_range, now_unix_secs};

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
