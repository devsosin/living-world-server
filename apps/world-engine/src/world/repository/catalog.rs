//! 월드 규칙이 읽는 정적 목록: 몬스터 종과 조우 테이블.

use std::sync::{Arc, OnceLock};

use living_world_domain::character::{ClassDef, Skill, TrainingDef, TrainingStage};
use living_world_domain::ids::{EncounterTableId, LocationId, MonsterSpeciesId, NpcId};
use living_world_domain::item::{DropTable, Item, Shop};
use living_world_domain::monster::{
    EncounterTable, MonsterSpecies, VariantTitleDef, VariantTraitDef,
};
use living_world_domain::npc::NpcDef;
use living_world_domain::unit::{Tavern, UnitJobDef};
use living_world_domain::world::{Dungeon, HiddenLocation, SceneRule, Trail};
use living_world_rules::trail::TrailIndex;

use crate::catalog_bundle::ItemBundle;

/// 시작 때 정해지고 바뀌지 않는 목록.
#[derive(Debug, Clone, Default)]
pub struct Catalog {
    pub species: Vec<MonsterSpecies>,
    pub tables: Vec<EncounterTable>,
    /// 레벨업으로 풀리는 스킬 정의.
    pub skills: Vec<Skill>,
    /// 아이템 정의 (가방·장비·드롭).
    pub items: Vec<Item>,
    /// 몬스터 종별 드롭 테이블.
    pub drop_tables: Vec<DropTable>,
    /// 정착지 상점 (design/23).
    pub shops: Vec<Shop>,
    /// 정착지 주점 (design/24).
    pub taverns: Vec<Tavern>,
    /// 주요 NPC (design/08·21). 장소별 목록은 ID 순이다.
    pub npcs: Vec<NpcDef>,
    /// 흔적 체인 (design/22).
    pub trails: Vec<Trail>,
    /// 체인 첫 지점의 칸 색인 (자동 발견 틱이 전체 흔적을 훑지 않게 한다). `trails` 와 함께 만든다.
    pub trail_index: TrailIndex,
    /// 숨은 장소와 던전 (design/22).
    pub hidden_locations: Vec<HiddenLocation>,
    pub dungeons: Vec<Dungeon>,
    /// 카탈로그 변경 번호 (도감 응답의 캐시 키).
    pub version: u32,
    /// 직업 정의와 선택 요건 (design/27, 유형별 행).
    pub classes: Vec<ClassDef>,
    /// 개체 변이 칭호·특성 정의 (D-045, 유형별 행).
    pub variant_titles: Vec<VariantTitleDef>,
    pub variant_traits: Vec<VariantTraitDef>,
    /// 용병·사병 직업 표 (design/33).
    pub unit_jobs: Vec<UnitJobDef>,
    /// 수련 활동표 (design/33, 시드 `training.json`).
    pub training: Vec<TrainingDef>,
    /// 수련 단계 (design/35, 시드 `training_stages.json`).
    pub training_stages: Vec<TrainingStage>,
    /// 장면 표 (design/30, 시드 `scenes.json`): 상황 키에서 후보 자산 이름으로.
    pub scenes: Vec<SceneRule>,
    /// `items` 에서 처음 필요할 때 한 번 만든 번들 (`items` 는 시작 뒤 바뀌지 않는다).
    pub(super) bundle: OnceLock<Arc<ItemBundle>>,
}

impl Catalog {
    /// 아이템 카탈로그 번들 (design/30): 스냅샷 `catalog_version` 과 `/catalog/*` 가 같은 값을 쓴다.
    pub fn item_bundle(&self) -> &Arc<ItemBundle> {
        self.bundle
            .get_or_init(|| Arc::new(ItemBundle::build(&self.items)))
    }

    pub fn table(&self, id: &EncounterTableId) -> Option<&EncounterTable> {
        self.tables.iter().find(|table| &table.id == id)
    }

    pub fn drops(&self, species: &MonsterSpeciesId) -> Option<&DropTable> {
        self.drop_tables
            .iter()
            .find(|table| &table.species == species)
    }

    /// 그 장소에 있는 NPC (ID 순, 시드가 같으면 재시작 뒤에도 같다).
    pub fn npcs_at<'a>(&'a self, location: &LocationId) -> impl Iterator<Item = &'a NpcDef> {
        self.npcs
            .iter()
            .filter(move |npc| &npc.location == location)
    }

    pub fn npc(&self, id: &NpcId) -> Option<&NpcDef> {
        self.npcs.iter().find(|npc| &npc.id == id)
    }

    pub fn species(&self, id: &MonsterSpeciesId) -> Option<&MonsterSpecies> {
        self.species.iter().find(|species| &species.id == id)
    }
}
