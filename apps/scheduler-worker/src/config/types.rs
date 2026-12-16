//! 설정 타입과 환경변수 읽기.

use std::env;
use std::time::Duration;

use thiserror::Error;

/// DB 접속 URL 환경변수 키 (필수). 명령 큐는 world-engine 과 같은 DB 에 있다. 값은 로그에 찍지 않는다.
pub const DATABASE_URL_KEY: &str = "DATABASE_URL";

/// 명령을 제출할 월드 ID 환경변수 키 (선택, 기본 `dev`).
pub const WORLD_ID_KEY: &str = "SCHEDULER_WORLD_ID";

/// 제출 간격(실제 밀리초) 환경변수 키 (선택, 기본 1000).
pub const TICK_MS_KEY: &str = "SCHEDULER_TICK_MS";

/// 기본 월드 ID.
const DEFAULT_WORLD_ID: &str = "dev";

/// 기본 제출 간격.
const DEFAULT_TICK_MS: u64 = 1_000;

/// 너무 짧은 간격을 막는 하한 (DB 부하).
const MIN_TICK_MS: u64 = 50;

/// 실행 설정.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub database_url: String,
    pub world_id: String,
    pub tick: Duration,
}

impl Config {
    /// 프로세스 환경에서 읽는다.
    ///
    /// # Errors
    /// 필수 키가 없거나 값이 올바르지 않으면 `ConfigError`.
    pub fn from_env() -> Result<Config, ConfigError> {
        Config::from_lookup(|key| env::var(key).ok())
    }

    /// 키 조회 함수에서 읽는다 (테스트가 환경을 건드리지 않게).
    ///
    /// # Errors
    /// 필수 키가 없거나 값이 올바르지 않으면 `ConfigError`.
    pub fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Result<Config, ConfigError> {
        let database_url = lookup(DATABASE_URL_KEY)
            .filter(|url| !url.trim().is_empty())
            .ok_or(ConfigError::Missing(DATABASE_URL_KEY))?;
        let world_id = lookup(WORLD_ID_KEY)
            .filter(|id| !id.trim().is_empty())
            .unwrap_or_else(|| DEFAULT_WORLD_ID.to_owned());
        let tick_ms = match lookup(TICK_MS_KEY) {
            None => DEFAULT_TICK_MS,
            Some(value) => match value.trim().parse::<u64>() {
                Ok(ms) if ms >= MIN_TICK_MS => ms,
                _ => {
                    return Err(ConfigError::Invalid {
                        key: TICK_MS_KEY,
                        value,
                    });
                }
            },
        };
        Ok(Config {
            database_url,
            world_id,
            tick: Duration::from_millis(tick_ms),
        })
    }
}

/// 설정 오류. 메시지에 DB URL 값은 넣지 않는다.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ConfigError {
    #[error("필수 환경변수 {0} 가 없다")]
    Missing(&'static str),
    #[error("환경변수 {key} 값이 올바르지 않다: {value}")]
    Invalid { key: &'static str, value: String },
}
