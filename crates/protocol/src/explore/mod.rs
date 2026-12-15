//! 흔적·숨은 장소·던전 계약 (design/15 "PHASE 2 계약 초안", design/22).

mod dungeon;
mod place;

pub use dungeon::{
    DungeonEntrance, DungeonStatus, DungeonSummary, DungeonView, RoomChoice, RoomKind, RoomResult,
    RoomView, SkillChange,
};
pub use place::{DiscoveredPlace, PlaceKind, PlacesView, TrailHint, TrailView};

#[cfg(test)]
mod tests;
