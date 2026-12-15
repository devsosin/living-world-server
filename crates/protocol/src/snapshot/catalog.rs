//! 스냅샷 `catalog`: 정의를 한 번 싣고 나머지는 ID 로 가리킨다.

use serde::{Deserialize, Serialize};

use crate::growth::SkillDef;
use crate::item::ItemDef;
use crate::squad::UnitSkillDef;

/// 정적 정의 묶음. `skills` 는 **발견한 스킬만** 담는다 (D-035).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Catalog {
    #[serde(default)]
    pub items: Vec<ItemDef>,
    #[serde(default)]
    pub skills: Vec<SkillDef>,
    /// 포획 몬스터 종별 고유 스킬 정의. 해금 레벨은 미리 보여도 된다 (design/26).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unit_skills: Vec<UnitSkillDef>,
}
