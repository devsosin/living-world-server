//! 지형 길찾기·이동 시간: 격자 + A*, 이동 수단(`MovementMode`) 속성을 인자로 받는다.

mod astar;
mod constants;
mod errors;
mod field;
mod find;
mod mode;
mod path;
mod progress;
mod road;
mod smooth;

pub use constants::{BASE_ROAD_SPEED_KMH, ROAD_MULTIPLIER, RUN_SPEED_FACTOR};
pub use errors::PathError;
pub use find::{find_path, find_path_with};
pub use mode::{ModeProfile, MovementMode};
pub use path::{TravelPath, TravelSegment};
pub use progress::PathSample;
pub use road::{road_route_at, road_seconds, route_path, route_seconds};

#[cfg(test)]
mod tests;
