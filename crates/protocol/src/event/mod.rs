//! 확정 이벤트: WebSocket 으로 흐르고 `state_version` 이 오른 뒤에만 발행한다.

mod envelope;
mod kind;
mod page;
mod payload;

pub use envelope::WorldEvent;
pub use kind::EventKind;
pub use page::{EventsPage, EventsQuery};
pub use payload::{EventBody, StateChangeCause};

#[cfg(test)]
mod tests;
