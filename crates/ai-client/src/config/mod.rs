//! AI 설정: 모드(`AI_MODE`, D-102·D-115)와 호출 예산·타임아웃·주기·차단기 값 (D-104·D-108, 모두 가설 기본값).
//!
//! 키 값은 읽지 않는다: 공급자 키는 있는지만 본다. 값은 어떤 로그·오류·응답에도 넣지 않는다.

mod types;

pub use types::{
    AI_AUTH_COOLDOWN_SECS_KEY, AI_BREAKER_FAILURES_KEY, AI_BREAKER_OPEN_SECS_KEY,
    AI_BUDGET_SHARES_KEY, AI_BUDGET_USD_KEY, AI_INTERVAL_CHIEF_SECS_KEY,
    AI_INTERVAL_WORLD_SECS_KEY, AI_MAX_CONCURRENT_KEY, AI_MODE_KEY, AI_TIERS_KEY,
    AI_TIMEOUT_INDIVIDUAL_SECS_KEY, AI_TIMEOUT_STRATEGIC_SECS_KEY, AI_TOKEN_BUDGET_KEY, AiConfig,
    AiConfigError, BreakerConfig, BudgetConfig, DEFAULT_TIER_ROUTING, LLM_CONFIG_KEY, LimitConfig,
    PRICE_TABLE_KEY, PROVIDER_KEY_NAMES, PROVIDERS, REPLAY_DIR_KEY, TIER_PROVIDER_KEYS,
    provider_key_report,
};

#[cfg(test)]
mod tests;
