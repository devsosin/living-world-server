//! 정적 월드 타입.

use serde::{Deserialize, Serialize};

use super::dungeon::{Dungeon, HiddenLocation};
use super::scene::SceneRule;
use super::trail::Trail;
use crate::character::{Character, ClassDef, Skill, TrainingDef, TrainingStage};
use crate::faction::Faction;
use crate::ids::LocationId;
use crate::item::{DropTable, Item, Shop};
use crate::map::GameMap;
use crate::monster::{EncounterTable, MonsterSpecies, VariantTitleDef, VariantTraitDef};
use crate::npc::NpcDef;
use crate::roamer::Roamer;
use crate::territory::Territory;
use crate::time::GameTime;
use crate::unit::{Army, Tavern, UnitJobDef};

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
    /// 몬스터 종별 드롭 테이블 (종마다 최대 하나). 옛 데이터에는 없다.
    #[serde(default)]
    pub drop_tables: Vec<DropTable>,
    /// 정착지 상점 (design/23). 옛 데이터에는 없다.
    #[serde(default)]
    pub shops: Vec<Shop>,
    /// 정착지 주점 (design/24). 옛 데이터에는 없다.
    #[serde(default)]
    pub taverns: Vec<Tavern>,
    /// 주요 NPC 정의 (design/08·21, 카탈로그 표). 옛 데이터에는 없다.
    #[serde(default)]
    pub npcs: Vec<NpcDef>,
    /// 흔적 체인 (design/22). 옛 데이터에는 없다.
    #[serde(default)]
    pub trails: Vec<Trail>,
    /// 흔적 체인으로 발견하는 숨은 장소 (던전 입구, D-031). 옛 데이터에는 없다.
    #[serde(default)]
    pub hidden_locations: Vec<HiddenLocation>,
    /// 던전 정의 (D-030). 옛 데이터에는 없다.
    #[serde(default)]
    pub dungeons: Vec<Dungeon>,
    /// 직업 정의와 선택 요건 (design/27, 유형별 행). 옛 데이터에는 없다.
    #[serde(default)]
    pub classes: Vec<ClassDef>,
    /// 개체 변이 칭호 (D-045, 표 모양만). 옛 데이터에는 없다.
    #[serde(default)]
    pub variant_titles: Vec<VariantTitleDef>,
    /// 개체 변이 특성 (D-045, 표 모양만). 옛 데이터에는 없다.
    #[serde(default)]
    pub variant_traits: Vec<VariantTraitDef>,
    /// 용병·사병 직업 표 (design/33, 카탈로그 표). 옛 데이터에는 없다.
    #[serde(default)]
    pub unit_jobs: Vec<UnitJobDef>,
    /// 수련 활동표 (design/33, 카탈로그 표). 옛 데이터에는 없다.
    #[serde(default)]
    pub training: Vec<TrainingDef>,
    /// 수련 단계 (design/35, 카탈로그 표). 옛 데이터에는 없다.
    #[serde(default)]
    pub training_stages: Vec<TrainingStage>,
    /// 장면 표 (design/30, 카탈로그 표): 상황 키에서 후보 자산 이름으로. 옛 데이터에는 없다.
    #[serde(default)]
    pub scenes: Vec<SceneRule>,
    /// 세력 (식량·병력·외교, D-008).
    pub factions: Vec<Faction>,
    /// 지역별 초기 통제 상태. 지역마다 정확히 하나.
    pub territories: Vec<Territory>,
    /// 배회 개체 (D-010): 앵커별 정의와 시작 상태.
    pub roamers: Vec<Roamer>,
    /// 이 카탈로그의 변경 번호 (DB 에서 읽었을 때 `catalog.meta.catalog_version`, 시드만 쓰면 0). 저장하지 않는다.
    #[serde(skip)]
    pub catalog_version: u32,
}
