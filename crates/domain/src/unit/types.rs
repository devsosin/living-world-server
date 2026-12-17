//! 유닛 타입.

use serde::{Deserialize, Serialize};

use super::growth::UnitGrowth;
use super::stat_sheet::UnitStatSheet;
use super::upkeep::UnitUpkeep;
use crate::EntityId;
use crate::attributes::Attributes;
use crate::ids::MonsterSpeciesId;

/// 유닛의 출처.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum UnitKind {
    Mercenary,
    Soldier,
    /// 포획 몬스터. 종을 기억한다.
    CapturedMonster {
        species: MonsterSpeciesId,
    },
}

/// 유닛 상태. 패배 시 부대 유닛은 부상이 된다 (DOC-4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnitStatus {
    Ready,
    Injured,
}

/// 고유 ID 를 가진 부대 구성원.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Unit {
    pub id: EntityId,
    pub name: String,
    pub kind: UnitKind,
    pub stats: Attributes,
    pub hp: u32,
    pub status: UnitStatus,
    /// 포획 몬스터의 레벨·경험치·유대감·스킬 (design/26). 그 밖의 유닛은 비어 있다.
    #[serde(flatten)]
    pub growth: UnitGrowth,
    /// 사기·용병 일급 (design/24). 비어 있으면 사기 70.
    #[serde(flatten)]
    pub upkeep: UnitUpkeep,
    /// 4종 스탯·희귀도·배분 (design/33). `base_stats` 가 없으면(옛 저장본) 비어 있고 `stats` 가 능력치의 전부다.
    #[serde(flatten)]
    pub sheet: UnitStatSheet,
}
