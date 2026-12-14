//! 드롭 테이블과 보류 전리품 (design/20 "드롭과 전리품").

use serde::{Deserialize, Serialize};

use crate::ids::{ItemId, MonsterSpeciesId};

/// 보류 전리품 최대 묶음 수. 넘치면 가장 오래된 것부터 폐기한다.
pub const PENDING_LOOT_LIMIT: usize = 5;

/// 드롭 후보 한 줄: 아이템과 가중치, 수량 범위(양 끝 포함).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DropEntry {
    pub item: ItemId,
    pub weight: u32,
    #[serde(default = "one")]
    pub min: u32,
    #[serde(default = "one")]
    pub max: u32,
}

/// 몬스터 종 하나의 드롭 테이블: `rolls` 번 굴려 후보 가중치와 `nothing`(꽝) 가중치 중에서 고른다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DropTable {
    pub species: MonsterSpeciesId,
    pub rolls: u32,
    /// 아무것도 나오지 않는 가중치. 생략하면 0.
    #[serde(default)]
    pub nothing: u32,
    pub entries: Vec<DropEntry>,
}

/// 가방이 가득 차 보류된 전리품. `gained_seq` 는 보류가 생긴 이벤트 순번이다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingLoot {
    pub item: ItemId,
    pub count: u32,
    pub gained_seq: u64,
}

fn one() -> u32 {
    1
}
