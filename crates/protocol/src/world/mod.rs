//! PHASE 1 세계 정보 계약: 세력·영토·사건 요약(스냅샷 `world`), 사건·영토·전쟁 이벤트 페이로드.
//!
//! 모든 새 필드는 선택이라 PHASE 0 클라이언트가 그대로 읽는다 (`PROTOCOL_VERSION` 유지).

mod chief;
mod event;
mod faction;
mod ids;
mod territory;
mod view;
mod war;

pub use chief::ChiefActionKind;
pub use event::{
    ContributionKind, ContributionView, WorldEventOutcome, WorldEventState, WorldEventSummary,
};
pub use faction::FactionView;
pub use ids::WorldEventId;
pub use territory::TerritoryView;
pub use view::WorldView;
pub use war::{WarOutcome, WarSide, WarStatus};

#[cfg(test)]
mod tests;
