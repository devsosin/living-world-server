//! 정적 MVP 월드: 지도, 시작 캐릭터·부대, 몬스터 종 표. JSON 에서 읽어 검증한다.

mod catalog;
mod constants;
mod dungeon;
mod errors;
mod loader;
mod politics;
mod roamers;
mod scene;
mod trail;
mod types;
mod validate;

pub use catalog::{
    CatalogRow, CatalogRows, CatalogTable, canonical_seed, canonical_value, catalog_tables,
    parse_seed, seed_rows, static_world_from_rows, static_world_from_seed,
};
pub use dungeon::{
    BRANCH_COUNT, DEFAULT_COOLDOWN_SECONDS, Dungeon, DungeonLoot, DungeonRewards, HiddenLocation,
    ROOM_COUNT, Room, RoomKind,
};
pub use errors::WorldError;
pub use loader::static_world;
pub use scene::{SceneDepth, SceneRule, SceneUse, is_asset_name};
pub use trail::{TRAIL_WAYPOINTS, Trail};
pub use types::StaticWorld;

#[cfg(test)]
mod tests;
