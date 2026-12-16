//! 설정 타입과 환경변수 읽기.

use std::env;

use living_world_ai_client::{AiConfig, AiConfigError, ai_chief_factions};
use thiserror::Error;

/// DB 접속 URL 환경변수 키 (필수, `off` 가 아닐 때). 값은 로그에 찍지 않는다.
pub const DATABASE_URL_KEY: &str = "DATABASE_URL";

/// 제안을 낼 월드 ID 환경변수 키 (선택, 기본 `dev`).
pub const WORLD_ID_KEY: &str = "AI_WORKER_WORLD_ID";

/// 기본 월드 ID.
const DEFAULT_WORLD_ID: &str = "dev";

/// 실행 설정.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub ai: AiConfig,
    pub database_url: Option<String>,
    pub world_id: String,
    /// AI Chief 를 켠 세력 (`AI_CHIEF_FACTIONS`, 기본 없음, D-107). world-engine 과 같은 값을 읽는다.
    pub ai_chief: Vec<String>,
}

impl Config {
    /// 프로세스 환경에서 읽는다.
    ///
    /// # Errors
    /// AI 설정 값이 올바르지 않거나, AI 가 켜졌는데 `DATABASE_URL` 이 없을 때.
    pub fn from_env() -> Result<Config, ConfigError> {
        Config::from_lookup(|key| env::var(key).ok())
    }

    /// 키 조회 함수에서 읽는다 (테스트가 환경을 건드리지 않게).
    ///
    /// # Errors
    /// AI 설정 값이 올바르지 않거나, AI 가 켜졌는데 `DATABASE_URL` 이 없을 때.
    pub fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Result<Config, ConfigError> {
        let ai = AiConfig::from_lookup(&lookup)?;
        let database_url = lookup(DATABASE_URL_KEY).filter(|url| !url.trim().is_empty());
        if ai.mode != living_world_protocol::AiMode::Off && database_url.is_none() {
            return Err(ConfigError::Missing(DATABASE_URL_KEY));
        }
        let world_id = lookup(WORLD_ID_KEY)
            .filter(|id| !id.trim().is_empty())
            .unwrap_or_else(|| DEFAULT_WORLD_ID.to_owned());
        Ok(Config {
            ai,
            database_url,
            world_id,
            ai_chief: ai_chief_factions(&lookup),
        })
    }
}

/// 설정 오류. 메시지에 값은 넣지 않는다 (키 이름만).
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ConfigError {
    #[error("필수 환경변수 {0} 가 없다")]
    Missing(&'static str),
    #[error(transparent)]
    Ai(#[from] AiConfigError),
}
