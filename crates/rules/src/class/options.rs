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

/// `advance_class` 로 갈 수 있는 전직 (이미 그 직업이면 없다). 기본 직업을 고른 캐릭터는 요건을 채운 전직 전부,
/// 모험가는 **이벤트 직업**(요건에 이벤트 완료가 있는 전직)만 — 이벤트 직업은 자기 요건만 본다 (SRV-174, 소유자 결정 2026-12-16).
pub fn advance_options(classes: &[ClassDef], character: &Character) -> Vec<Job> {
    let from_adventurer = character.job == Job::Adventurer;
    if !character.job.is_basic() && !from_adventurer {
        return Vec::new();
    }
    let mut open: Vec<&ClassDef> = classes
        .iter()
        .filter(|def| def.kind == ClassKind::Advanced && met(character, def))
        .filter(|def| !from_adventurer || is_event_job(def))
        .collect();
    open.sort_by_key(|def| def.order);
    open.into_iter().map(|def| def.id).collect()
}

/// 지금 고를 수 있는 종류(기본·전직)에 속하지만 요건을 채우지 못한 직업의 종류 (표시 순서). 직업 ID·이름·요건은 돌려주지 않는다:
/// 스냅샷은 "있다는 것" 만 잠긴 "???" 항목으로 보인다 (G-2). `basic_options`·`advance_options` 와 같은 자격 조건을 쓴다.
pub fn locked_options(classes: &[ClassDef], character: &Character) -> Vec<ClassKind> {
    let from_adventurer = character.job == Job::Adventurer;
    let mut locked: Vec<&ClassDef> = classes
        .iter()
        .filter(|def| def.id != character.job && !met(character, def))
        .filter(|def| match def.kind {
            ClassKind::Basic => from_adventurer,
            ClassKind::Advanced => {
                (from_adventurer && is_event_job(def)) || character.job.is_basic()
            }
            ClassKind::Starting => false,
        })
        .collect();
    locked.sort_by_key(|def| (def.kind as u8, def.order));
    locked.into_iter().map(|def| def.kind).collect()
}

/// 이벤트 직업인가: 요건에 이벤트 완료가 들어 있다.
pub(super) fn is_event_job(def: &ClassDef) -> bool {
    def.requirements
        .iter()
        .any(|requirement| matches!(requirement, ClassRequirement::EventCompleted { .. }))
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
        ClassRequirement::StatBaseAtLeast { stat, min } => {
            character.stat_totals(character.level).get(*stat) >= *min
        }
        ClassRequirement::PassiveAtLeast { passive, level } => character
            .passive_level(passive)
            .is_some_and(|current| current >= *level),
    }
}
