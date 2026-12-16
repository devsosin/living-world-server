//! scheduler-worker: 일정한 간격으로 "만기 작업 처리"(`settle_due`) 명령을 명령 큐에 제출한다 (D-105 A).
//! 상태는 직접 바꾸지 않는다. 처리와 커밋은 world-engine(`SCHEDULER_MODE=external`)이 한다.
//! 워커가 여러 개 떠도 같은 구간의 멱등 키가 같아 명령은 한 번만 들어간다.

mod config;
mod prune;
mod submit;

pub use config::{Config, ConfigError};
pub use prune::{RETAIN_DAYS, prune_if_due};
pub use submit::{run, submit_tick};
