//! 도메인 모델: 개체, 월드 상태, 이벤트 타입.

pub mod attributes;
pub mod character;
pub mod event;
pub mod faction;
pub mod ids;
pub mod item;
pub mod map;
pub mod monster;
pub mod npc;
pub mod party;
pub mod quest;
pub mod roamer;
pub mod stats;
pub mod territory;
pub mod time;
pub mod unit;
pub mod visibility;
pub mod world;

pub use ids::EntityId;
