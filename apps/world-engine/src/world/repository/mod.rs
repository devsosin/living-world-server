//! 메모리 저장소: 단일 writer 액터와 그 기록(이벤트 로그, 멱등 키). DB 는 PHASE 1 이후.

mod catalog;
mod events;
mod idempotency;
mod initial;
mod jobs;
mod nearby;
mod store;
mod travel_log;

pub use catalog::Catalog;
pub use events::EventLog;
pub use idempotency::{IdempotencyLog, Lookup};
pub use initial::{builtin_state, initial_state, playable_state};
pub use jobs::{JobKind, JobQueue};
pub use nearby::NearbyBus;
pub use store::WorldStore;
pub use travel_log::TravelLog;

#[cfg(test)]
mod tests;
