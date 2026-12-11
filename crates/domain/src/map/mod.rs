//! 지도: 지역·장소·경로와 노드·간선 그래프. 이동 판정은 그래프로, 좌표는 표시용 보간에 쓴다.

mod errors;
mod graph;
mod interpolate;
mod types;
mod validate;

pub use errors::MapError;
pub use graph::GameMap;
pub use types::{Location, LocationKind, MapPoint, Region, Route};

#[cfg(test)]
mod tests;
