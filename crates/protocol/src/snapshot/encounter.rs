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
    /// 이 조우로 맞서는 마릿수 (D-053). 번호는 `id` 부터 `count` 개를 쓴다. 한 마리면 와이어에 싣지 않는다 (옛 저장본·클라이언트와 같은 모양, 1).
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub count: u32,
}

fn one() -> u32 {
    1
}

fn is_one(count: &u32) -> bool {
    *count == 1
}
