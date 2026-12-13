//! 정적 월드 타입.

use serde::{Deserialize, Serialize};

use crate::character::{Character, Skill};
use crate::faction::Faction;
use crate::ids::LocationId;
use crate::item::Item;
use crate::map::GameMap;
use crate::monster::{EncounterTable, MonsterSpecies};
use crate::roamer::Roamer;
use crate::territory::Territory;
use crate::time::GameTime;
use crate::unit::Army;

/// 새 월드가 시작할 때의 전체 상태.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StaticWorld {
    /// 데이터가 가칭·가설임을 밝히는 주석.
    pub note: String,
    pub map: GameMap,
    /// 시작 위치 (성문). 패배 시 후송지이기도 하다.
    pub start_location: LocationId,
    pub start_time: GameTime,
    pub character: Character,
    pub army: Army,
    pub species: Vec<MonsterSpecies>,
    pub encounter_tables: Vec<EncounterTable>,
    pub skills: Vec<Skill>,
    pub items: Vec<Item>,
    /// 세력 (식량·병력·외교, D-008).
    pub factions: Vec<Faction>,
    /// 지역별 초기 통제 상태. 지역마다 정확히 하나.
    pub territories: Vec<Territory>,
    /// 배회 개체 (D-010): 앵커별 정의와 시작 상태.
    pub roamers: Vec<Roamer>,
}
