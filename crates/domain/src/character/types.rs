//! 캐릭터 타입.

use serde::{Deserialize, Serialize};

use super::job::Job;
use super::stamina::Stamina;
use crate::EntityId;
use crate::ids::SkillId;
use crate::item::{Equipment, Inventory};
use crate::stats::Stats;
use crate::time::Position;

/// 경험치를 얻은 결과.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExpGain {
    pub levels_gained: u32,
    pub unlocked_skills: Vec<SkillId>,
}

/// 플레이어 캐릭터.
///
/// `level`·`exp`·`stats` 는 서로 맞물려 있으므로 `gain_exp`/`lose_exp` 로만 바꾼다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Character {
    pub id: EntityId,
    pub name: String,
    pub job: Job,
    pub level: u32,
    /// 누적 경험치.
    pub exp: u64,
    pub hp: u32,
    pub mp: u32,
    pub stats: Stats,
    pub gold: u32,
    pub food: u32,
    /// 조련(테이밍) 스킬 수치. 포획 성공률 식의 `조련 스킬` 항이다.
    pub taming: u32,
    pub position: Position,
    pub skills: Vec<SkillId>,
    pub inventory: Inventory,
    /// 착용 장비 4칸. 옛 저장본에는 없어 빈 장비로 읽는다.
    #[serde(default, skip_serializing_if = "Equipment::is_empty")]
    pub equipment: Equipment,
    /// 스태미나 (달리기, D-005 A). 없으면 생략한다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stamina: Option<Stamina>,
}
