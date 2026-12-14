//! 요건을 채운 직업 후보. 미충족 직업은 후보에 나오지 않는다 (스킬 숨김 원칙과 같다).

use living_world_domain::character::{
    CLASSES, Character, ClassDef, ClassKind, ClassRequirement, Job,
};
use living_world_domain::ids::SkillId;

/// `adventurer` 가 `choose_class` 로 고를 수 있는 기본 직업 (요건표 순서).
pub fn basic_options(character: &Character) -> Vec<Job> {
    if character.job != Job::Adventurer {
        return Vec::new();
    }
    options(character, ClassKind::Basic)
}

/// 기본 직업을 고른 뒤 `advance_class` 로 갈 수 있는 전직 (이미 그 직업이면 없다).
pub fn advance_options(character: &Character) -> Vec<Job> {
    if !character.job.is_basic() {
        return Vec::new();
    }
    options(character, ClassKind::Advanced)
}

fn options(character: &Character, kind: ClassKind) -> Vec<Job> {
    CLASSES
        .iter()
        .filter(|def| def.kind == kind && met(character, def))
        .map(|def| def.job)
        .collect()
}

pub(super) fn met(character: &Character, def: &ClassDef) -> bool {
    def.requires.iter().all(|requirement| match *requirement {
        ClassRequirement::WeaponLevel { weapon, level } => character
            .weapon_proficiency
            .iter()
            .any(|entry| entry.weapon_type == weapon && entry.level() >= level),
        ClassRequirement::Skill(skill) => character.has_skill(&SkillId::new(skill)),
    })
}
