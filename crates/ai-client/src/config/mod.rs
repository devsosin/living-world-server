//! AI 설정: 모드(`AI_MODE`, D-102·D-115)와 호출 예산·타임아웃·주기·차단기 값 (D-104·D-108, 모두 가설 기본값).
//!
//! 키 값은 읽지 않는다: 공급자 키는 있는지만 본다. 값은 어떤 로그·오류·응답에도 넣지 않는다.

mod types;

pub use types::{
    AI_MODE_KEY, AI_TOKEN_BUDGET_KEY, AiConfig, AiConfigError, BreakerConfig, BudgetConfig,
    LLM_CONFIG_KEY, PRICE_TABLE_KEY, PROVIDER_KEY_NAMES, REPLAY_DIR_KEY,
};

#[cfg(test)]
mod tests;
