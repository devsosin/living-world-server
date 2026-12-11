//! 도메인 모델: 개체, 월드 상태, 이벤트 타입.

pub mod character;
pub mod ids;
pub mod item;
pub mod map;
pub mod monster;
pub mod stats;
pub mod time;
pub mod unit;
pub mod world;

pub use ids::EntityId;
