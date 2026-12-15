//! 포획 몬스터 성장 계약: 유대감 변화 사유와 종별 고유 스킬 정의 (design/26).
//!
//! 전투 종료 이벤트 순서: 승리 정산 → `unit_xp_gained` → `unit_level_up` → `unit_skill_unlocked` → `bond_changed`.
//! 같은 전투 ID 의 정산은 한 번이다. 몬스터 스킬 발동은 이벤트가 아니라 전투 프레임 이벤트 `unit_skill_used` 다.

use living_world_domain::unit::UnitSkillDef as DomainSkillDef;
use serde::{Deserialize, Serialize};

/// `bond_changed.reason`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BondReason {
    /// 승리 전투에 참가해 끝까지 남았다.
    BattleWon,
    /// 일일 정산에서 식량이 충족됐다.
    Fed,
    /// 수동 급식 (`feed_unit`).
    FeedAction,
    /// 쓰러졌다.
    Downed,
    /// 굶었다.
    Starved,
}

/// 몬스터 스킬 종류.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnitSkillKind {
    Passive,
    /// 쿨다운이 있는 자동 발동 액티브.
    Active,
}

/// `catalog.unit_skills[]` 한 줄.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnitSkillDef {
    pub id: String,
    pub species: String,
    pub name: String,
    pub kind: UnitSkillKind,
    pub unlock_level: u32,
    pub description: String,
}

impl From<&DomainSkillDef> for UnitSkillDef {
    fn from(def: &DomainSkillDef) -> UnitSkillDef {
        UnitSkillDef {
            id: def.id.to_owned(),
            species: def.species.to_owned(),
            name: def.name.to_owned(),
            kind: if def.active {
                UnitSkillKind::Active
            } else {
                UnitSkillKind::Passive
            },
            unlock_level: def.unlock_level,
            description: def.description.to_owned(),
        }
    }
}

/// 전투 유닛 정보의 스킬 한 줄. 쿨다운이 돌고 있으면 남은 틱.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnitSkillState {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cooldown: Option<u32>,
}
