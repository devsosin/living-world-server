//! 스냅샷 `catalog`: 정의를 한 번 싣고 나머지는 ID 로 가리킨다.

use living_world_domain::monster::UnitTraitDef;
use serde::{Deserialize, Serialize};

use crate::growth::SkillDef;
use crate::item::ItemDef;
use crate::squad::UnitSkillDef;

/// 정적 정의 묶음. `skills` 는 **발견한 스킬만** 담는다 (D-035).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Catalog {
    /// 아이템 정의. 요청에 `X-Catalog-Version` 이 있으면(번들 로더가 있는 클라이언트) 생략한다 (design/30 4절).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<ItemDef>,
    #[serde(default)]
    pub skills: Vec<SkillDef>,
    /// 포획 몬스터 종별 고유 스킬 정의. 해금 레벨은 미리 보여도 된다 (design/26).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unit_skills: Vec<UnitSkillDef>,
    /// 개체 변이 특성 정의 (종별, D-045). 개체의 `variant.traits[]` 가 가리킨다.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unit_traits: Vec<UnitTraitDef>,
}
