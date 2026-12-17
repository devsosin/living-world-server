//! 스킬 사용의 스탯 요건 (D-039). 평가 기준은 `effective_stats` 다.

use living_world_domain::attributes::Attributes;
use living_world_domain::character::{Skill, StatKind};

/// 요건 미달 사유. 프로토콜은 `SKILL_REQUIREMENT_NOT_MET` 의 메시지에 이 값을 담는다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RequirementUnmet {
    pub stat: StatKind,
    pub required: u32,
    pub actual: u32,
}

/// 모든 요건을 채웠는지 본다. 첫 미달 요건을 돌려준다.
///
/// # Errors
/// 능력치가 모자라면 `RequirementUnmet`.
pub fn check_requirements(skill: &Skill, effective: &Attributes) -> Result<(), RequirementUnmet> {
    for requirement in &skill.requirements {
        let actual = stat_value(effective, requirement.stat);
        if actual < requirement.min {
            return Err(RequirementUnmet {
                stat: requirement.stat,
                required: requirement.min,
                actual,
            });
        }
    }
    Ok(())
}

fn stat_value(stats: &Attributes, stat: StatKind) -> u32 {
    match stat {
        StatKind::MaxHp => stats.max_hp,
        StatKind::MaxMp => stats.max_mp,
        StatKind::Attack => stats.attack,
        StatKind::Defense => stats.defense,
        StatKind::Accuracy => stats.accuracy,
        StatKind::Evasion => stats.evasion,
    }
}
