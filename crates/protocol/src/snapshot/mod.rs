//! 스냅샷: `GET /worlds/{world_id}/snapshot` 과 재접속 대체 메시지.

mod clock;
mod encounter;
mod movement;
mod nearby;
mod view;

pub use clock::WorldClock;
pub use encounter::Encounter;
pub use living_world_domain::map::Bearing;
pub use living_world_domain::roamer::{Attitude, Trend};
pub use movement::Movement;
pub use nearby::{NearbyEntry, NearbyId, NearbyKind, NearbySize, NearbyTier, NearbyView};
pub use view::Snapshot;

#[cfg(test)]
mod tests;
