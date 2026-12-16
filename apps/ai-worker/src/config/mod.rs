//! 환경변수 설정: AI 모드·키 이름은 `ai-client` 가 읽고, 여기서는 DB 와 월드만 더한다.

mod types;

pub use types::{Config, ConfigError};

#[cfg(test)]
mod tests;
