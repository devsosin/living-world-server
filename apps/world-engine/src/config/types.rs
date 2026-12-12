//! 설정 타입과 환경변수 읽기.

use std::env;
use std::net::SocketAddr;

use thiserror::Error;

/// 바인드 주소 환경변수 키 (예: `127.0.0.1:8080`).
pub const BIND_ADDR_KEY: &str = "WORLD_ENGINE_ADDR";

/// 실행 설정.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub bind_addr: SocketAddr,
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
        let value = lookup(BIND_ADDR_KEY).ok_or(ConfigError::Missing(BIND_ADDR_KEY))?;
        let bind_addr = value.parse().map_err(|_| ConfigError::Invalid {
            key: BIND_ADDR_KEY,
            value,
        })?;
        Ok(Config { bind_addr })
    }
}

/// 설정 오류.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ConfigError {
    #[error("필수 환경변수 {0} 가 없다")]
    Missing(&'static str),
    #[error("환경변수 {key} 값이 주소 형식이 아니다: {value}")]
    Invalid { key: &'static str, value: String },
}
