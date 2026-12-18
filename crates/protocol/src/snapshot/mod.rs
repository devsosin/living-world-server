//! 스냅샷: `GET /worlds/{world_id}/snapshot` 과 재접속 대체 메시지.

mod catalog;
mod character;
mod clock;
mod encounter;
mod movement;
mod nearby;
mod players;
mod scene;
mod view;

pub use catalog::Catalog;
pub use character::CharacterView;
pub use clock::WorldClock;
pub use encounter::Encounter;
pub use living_world_domain::map::Bearing;
pub use living_world_domain::roamer::{Attitude, Trend};
pub use movement::Movement;
pub use nearby::{NearbyEntry, NearbyId, NearbyKind, NearbySize, NearbyTier, NearbyView};
pub use players::{
    NearbyPlayerView, PartyPlayerView, PlayerFacts, PlayerView, Viewer, visible_players,
};
pub use scene::SceneView;
pub use view::Snapshot;

#[cfg(test)]
mod tests;
