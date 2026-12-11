//! 조우.

use living_world_domain::EntityId;
use living_world_domain::ids::MonsterSpeciesId;
use serde::{Deserialize, Serialize};

/// 도착 시점에 만난 상대. 전투·테이밍 계약은 server#17 이다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Encounter {
    pub id: EntityId,
    pub species: MonsterSpeciesId,
    pub name: String,
    pub tameable: bool,
}
