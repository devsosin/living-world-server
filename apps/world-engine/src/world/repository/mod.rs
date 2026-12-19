//! 메모리 저장소: 단일 writer 액터와 그 기록(이벤트 로그, 멱등 키). DB 는 PHASE 1 이후.

mod catalog;
mod chat;
mod event_copies;
mod events;
mod idempotency;
mod initial;
mod nearby;
mod proposals;
mod signal;
mod store;
mod travel_log;

pub use catalog::Catalog;
pub use chat::{ChatBook, ChatBus, ChatRoom, is_blocked};
pub use event_copies::EventCopies;
pub use events::EventLog;
pub use idempotency::{IdempotencyLog, Lookup};
pub(crate) use initial::schedule_personal;
pub use initial::{builtin_state, initial_state, playable_state, playable_state_from};
pub use nearby::NearbyBus;
pub use proposals::{ProposalLedger, ProposalLedgerDoc};
pub use signal::ClientSignal;
pub use store::WorldStore;
pub use travel_log::TravelLog;

#[cfg(test)]
mod tests;
