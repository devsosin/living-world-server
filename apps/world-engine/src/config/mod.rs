//! 환경변수 설정. 필수 키가 없거나 값이 틀리면 시작하지 않는다.

mod types;

pub use types::{Config, ConfigError, SchedulerMode};

#[cfg(test)]
mod tests;
