//! 요건을 채운 직업 후보. 미충족 직업은 후보에 나오지 않는다 (스킬 숨김 원칙과 같다).
//! 요건 유형마다 판정 핸들러 하나가 `requirement_met` 의 `match` 에 있다 (design/27, 새 유형을 빠뜨리면 컴파일 오류).

use living_world_domain::character::{Character, ClassDef, ClassKind, ClassRequirement, Job};

/// `adventurer` 가 `choose_class` 로 고를 수 있는 기본 직업 (정의 순서).
pub fn basic_options(classes: &[ClassDef], character: &Character) -> Vec<Job> {
    if character.job != Job::Adventurer {
        return Vec::new();
    }
    options(classes, character, ClassKind::Basic)
}

/// 기본 직업을 고른 뒤 `advance_class` 로 갈 수 있는 전직 (이미 그 직업이면 없다).
pub fn advance_options(classes: &[ClassDef], character: &Character) -> Vec<Job> {
    if !character.job.is_basic() {
        return Vec::new();
    }
    options(classes, character, ClassKind::Advanced)
}

fn options(classes: &[ClassDef], character: &Character, kind: ClassKind) -> Vec<Job> {
    let mut open: Vec<&ClassDef> = classes
        .iter()
        .filter(|def| def.kind == kind && met(character, def))
        .collect();
    open.sort_by_key(|def| def.order);
    open.into_iter().map(|def| def.id).collect()
}

pub(super) fn met(character: &Character, def: &ClassDef) -> bool {
    def.requirements
        .iter()
        .all(|requirement| requirement_met(character, requirement))
}

/// 요건 유형별 핸들러.
fn requirement_met(character: &Character, requirement: &ClassRequirement) -> bool {
    match requirement {
        ClassRequirement::WeaponProficiency { weapon, level } => character
            .weapon_proficiency
            .iter()
            .any(|entry| entry.weapon_type == *weapon && entry.level() >= *level),
        ClassRequirement::SkillDiscovered { skill } => character.has_skill(skill),
        ClassRequirement::EventCompleted { event } => character.has_completed_event(event),
    }
}
