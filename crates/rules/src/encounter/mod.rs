//! 조우 상대 무리 구성 (D-053·D-054): 종 기본 무리 크기·지역 위험도·깊이·플레이어 쪽 전력에서 마릿수·레벨·보상을 정한다. 순수 계산이다.

mod backdrop;
mod constants;
mod depth;
mod group;
mod lock;

pub use backdrop::battle_terrain;
pub use constants::{
    ABSOLUTE_GROUP_CAP, AFFORD_PERCENT, BASE_RATIO_PERCENT, CORE_KM, DANGER_RATIO_PERCENT, DEEP_KM,
    EDGE_KM, MAX_RATIO_PERCENT, SIDE_RATIO_STEP, SOLO_RATIO_PERCENT, TRADE_ROAD_KM,
};
pub use depth::{DepthTier, depth_at, leader_stats, scaled_reward};
pub use group::{GroupInput, PackPick, group_size, power};
pub use lock::{LockError, acquire, check_access, release_battle};

#[cfg(test)]
mod tests;
