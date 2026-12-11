//! 스킬 정의.

use serde::{Deserialize, Serialize};

use crate::ids::SkillId;

/// 스킬 종류.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SkillKind {
    /// 전투 중 MP 를 써서 쓰는 스킬.
    Active { mp_cost: u32 },
    /// 항상 적용되는 스킬.
    Passive,
}

/// 스킬 정의. 지정한 레벨에 도달하면 해금된다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Skill {
    pub id: SkillId,
    pub name: String,
    pub kind: SkillKind,
    pub unlock_level: u32,
}
