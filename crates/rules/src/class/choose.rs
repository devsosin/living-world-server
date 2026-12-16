//! `choose_class`·`advance_class`: 요건을 채운 후보만 고를 수 있다.

use living_world_domain::character::{Character, ClassDef, Job, class_def};
use living_world_domain::ids::SkillId;
use thiserror::Error;

use super::options::{advance_options, basic_options, is_event_job, met};

/// 직업 변경 결과.
#[derive(Debug, Clone, PartialEq)]
pub struct ClassChange {
    pub character: Character,
    pub from: Job,
    pub to: Job,
    /// 이 직업이 부여한 스킬 (상인의 흥정). 새로 얻었을 때만.
    pub granted: Option<SkillId>,
}

/// 거절 사유. 거절되면 상태는 그대로다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ClassError {
    /// 이미 기본 직업을 골랐다 (`INVALID_ACTION`).
    #[error("이미 직업을 골랐다")]
    AlreadyChosen,
    /// 기본 직업을 먼저 골라야 한다 (`INVALID_ACTION`).
    #[error("먼저 기본 직업을 골라야 한다")]
    NoBaseClass,
    /// 요건을 채우지 못했거나 후보가 아니다 (`CLASS_REQUIREMENT_NOT_MET`). 요건 내용은 알리지 않는다.
    #[error("직업 요건을 채우지 못했다")]
    RequirementNotMet,
}

/// 모험가가 기본 직업을 고른다 (한 번만, 요건을 채운 후보만). 능력치 곡선이 바뀌고 레벨·경험치는 그대로다.
///
/// # Errors
/// 이미 골랐거나 요건 미충족.
pub fn choose_class(
    classes: &[ClassDef],
    character: &Character,
    target: Job,
) -> Result<ClassChange, ClassError> {
    if character.job != Job::Adventurer {
        return Err(ClassError::AlreadyChosen);
    }
    if !basic_options(classes, character).contains(&target) {
        return Err(ClassError::RequirementNotMet);
    }
    Ok(apply(classes, character, target))
}

/// 기본 직업에서 전직한다 (부모 곡선을 이어받고 직업이 부여하는 스킬을 얻는다).
///
/// # Errors
/// 기본 직업 전이거나 요건 미충족.
pub fn advance_class(
    classes: &[ClassDef],
    character: &Character,
    target: Job,
) -> Result<ClassChange, ClassError> {
    // 모험가는 이벤트 직업만 바로 받는다. 그 밖의 전직은 기본 직업이 먼저다.
    if character.job == Job::Adventurer && !class_def(classes, target).is_some_and(is_event_job) {
        return Err(ClassError::NoBaseClass);
    }
    let reachable = advance_options(classes, character).contains(&target)
        && class_def(classes, target).is_some_and(|def| met(character, def));
    if !reachable {
        return Err(ClassError::RequirementNotMet);
    }
    Ok(apply(classes, character, target))
}

fn apply(classes: &[ClassDef], character: &Character, target: Job) -> ClassChange {
    let mut next = character.clone();
    let from = next.job;
    if target.is_basic() {
        next.class_base = Some(target);
    } else if next.class_base.is_none() {
        next.class_base = Some(from);
    }
    next.job = target;
    next.stats = next.base_stats(next.level);
    let granted = class_def(classes, target)
        .and_then(|def| def.grants_skill.clone())
        .filter(|skill| next.discover_skill(skill.clone()));
    ClassChange {
        character: next,
        from,
        to: target,
        granted,
    }
}
