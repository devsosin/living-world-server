//! 순수 규칙: 전투, 포획, 이동, 확률 계산. I/O·시계 읽기를 하지 않는다 (시각·난수는 인자로 받는다).

pub mod actions;
pub mod affinity;
pub mod army;
pub mod attributes;
pub mod battle;
pub mod bond;
pub mod capture;
pub mod chief;
pub mod class;
pub mod dialogue;
pub mod dungeon;
pub mod encounter;
pub mod events;
pub mod growth;
pub mod item;
pub mod leadership;
pub mod loot;
pub mod movement;
pub mod party;
pub mod passive;
pub mod perception;
pub mod probability;
pub mod quest;
pub mod random;
pub mod recovery;
pub mod scene;
pub mod skill;
pub mod stamina;
pub mod state;
pub mod trade;
pub mod trail;
pub mod training;
pub mod variant;
pub mod visibility;
pub mod war;

pub use living_world_domain::EntityId;
pub use probability::clamp_probability;

#[cfg(test)]
mod tests;
