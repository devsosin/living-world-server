//! 메모리 저장소: 단일 writer 액터와 그 기록(이벤트 로그, 멱등 키). DB 는 PHASE 1 이후.

mod events;
mod idempotency;
mod initial;
mod store;

pub use events::EventLog;
pub use idempotency::{IdempotencyLog, Lookup};
pub use initial::{builtin_state, initial_state};
pub use store::WorldStore;

#[cfg(test)]
mod tests;
