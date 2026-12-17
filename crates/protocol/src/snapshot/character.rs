//! 스냅샷 `character`: 도메인 `Character` 에 PHASE 2 값이 붙는다 (모두 선택).

use living_world_domain::EntityId;
use living_world_domain::attributes::{AttributeEntry, Attributes, StatEntry};
use living_world_domain::character::{Character, MAX_LEVEL, Stamina, exp_for_level};
use living_world_domain::ids::SkillId;
use living_world_domain::time::Position;
use serde::{Deserialize, Serialize};

use crate::growth::{
    AutoTrainingView, CharacterJob, ClassOption, PassiveView, SkillProgress, StartingWeaponOption,
    TrainingView, TrainingWindowView, WeaponProficiency,
};
use crate::item::{EquipmentView, InventoryView};

/// 스냅샷 `character`. PHASE 0·1 필드는 그대로이고 `job` 은 와이어 직업 값([`CharacterJob`])이다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CharacterView {
    pub id: EntityId,
    pub name: String,
    pub job: CharacterJob,
    pub level: u32,
    pub exp: u64,
    /// 레벨 상한 (`MAX_LEVEL`).
    #[serde(default = "max_level")]
    pub level_cap: u32,
    /// 현재 레벨의 시작 누적 경험치 (D-141 곡선). 경험치 막대의 0%.
    #[serde(default)]
    pub exp_level_start: u64,
    /// 다음 레벨의 시작 누적 경험치. 최고 레벨이면 `null`.
    #[serde(default)]
    pub exp_next_level: Option<u64>,
    pub hp: u32,
    pub mp: u32,
    pub stats: Attributes,
    pub gold: u32,
    pub food: u32,
    pub taming: u32,
    pub position: Position,
    /// 발견한 스킬 ID (D-035). 미발견 스킬은 어디에도 없다.
    pub skills: Vec<SkillId>,
    pub inventory: InventoryView,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stamina: Option<Stamina>,
    /// 시작 무기를 이미 골랐는가. 옛 서버·저장본은 생략(`false`).
    #[serde(default)]
    pub starting_weapon_chosen: bool,
    /// 시작 무기 선택 대기 중일 때의 후보 (`choose_starting_weapon` 의 `target_id`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub starting_weapon_options: Vec<StartingWeaponOption>,
    /// 요건을 채운 직업 후보 (`choose_class`·`advance_class` 의 `target_id`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub class_options: Vec<ClassOption>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub weapon_proficiency: Vec<WeaponProficiency>,
    /// 단련 진행: 걷기·맷집·무기 숙련 4계열 (design/33). 서버 계산값이고 정확한 값이 보인다.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub passives: Vec<PassiveView>,
    /// 수련 진행: 힘·체력·민첩·지능 4개 (design/33 수련). 서버 계산값이고 항상 4개다.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub training: Vec<TrainingView>,
    /// 켜져 있는 자동 수련 세션 (design/34 C). 없으면 빠진다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_training: Option<AutoTrainingView>,
    /// 단계 한정 수련의 창 (design/35). 단계가 없으면 빠진다. 숨은 점수·호감도 값은 없고 거친 단계만 있다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub training_window: Option<TrainingWindowView>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub equipment: Option<EquipmentView>,
    /// 장비·무기 숙련을 반영한 능력치 (서버 계산값).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effective_stats: Option<Attributes>,
    /// 발견한 스킬의 숙련 진행.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skill_progress: Vec<SkillProgress>,
    /// 스탯 4종의 합계와 구성(직업·성장·배분·수련). 서버 계산값이고 항상 4개다.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub base_stats: Vec<StatEntry>,
    /// 아직 배분하지 않은 스탯 포인트 (`allocate_stat`).
    #[serde(default)]
    pub unspent_points: u32,
    /// 능력치 6종의 값과 구성 목록(`parts`). `value` 는 `effective_stats` 와 같다.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attributes: Vec<AttributeEntry>,
}

impl From<&Character> for CharacterView {
    /// PHASE 2 값은 비운 채 도메인 캐릭터를 옮긴다. 엔진이 알고 있는 값은 이후 채운다.
    fn from(character: &Character) -> CharacterView {
        CharacterView {
            id: character.id,
            name: character.name.clone(),
            job: CharacterJob::from(character.job),
            level: character.level,
            exp: character.exp,
            level_cap: MAX_LEVEL,
            exp_level_start: exp_for_level(character.level),
            exp_next_level: (character.level < MAX_LEVEL)
                .then(|| exp_for_level(character.level + 1)),
            hp: character.hp,
            mp: character.mp,
            stats: character.stats,
            gold: character.gold,
            food: character.food,
            taming: character.taming,
            position: character.position.clone(),
            skills: character.skills.clone(),
            inventory: InventoryView::new(&character.inventory, None),
            stamina: character.stamina,
            starting_weapon_chosen: false,
            starting_weapon_options: Vec::new(),
            class_options: Vec::new(),
            weapon_proficiency: Vec::new(),
            passives: Vec::new(),
            training: Vec::new(),
            auto_training: None,
            training_window: None,
            equipment: None,
            effective_stats: None,
            skill_progress: Vec::new(),
            base_stats: Vec::new(),
            unspent_points: character.unspent_points,
            attributes: Vec::new(),
        }
    }
}

/// 옛 저장본·픽스처에 `level_cap` 이 없을 때의 값.
fn max_level() -> u32 {
    MAX_LEVEL
}
