//! 확정 이벤트: WebSocket 으로 흐르고 `state_version` 이 오른 뒤에만 발행한다.

mod catch_up;
mod envelope;
mod kind;
mod narration;
mod nearby;
mod page;
mod payload;
mod session;

pub use catch_up::{CatchUp, CatchUpReason, Highlight, HighlightKind};
pub use envelope::WorldEvent;
pub use kind::EventKind;
pub use narration::{EncounterSource, Narration, NarrationTrigger};
pub use nearby::NearbyMessage;
pub use page::{EventsPage, EventsQuery};
pub use payload::{EventBody, SkillSeenSource, StateChangeCause};
pub use session::SessionMessage;

#[cfg(test)]
mod tests;
