//! 스킬 발견·숙련, 스탯 요건, 무기 숙련 규칙 (design/21, D-035·D-037·D-038·D-039). 순수 계산이다.
//!
//! 발견 조건은 서버 전용 데이터(`living_world_domain::character::DISCOVERIES`)이고 이 모듈의 어떤 값도
//! 프로토콜로 나가지 않는다. 클라이언트에는 발견한 스킬의 숙련 단계와 양자화된 `fill` 만 간다.

mod discovery;
mod learn;
mod mastery;
mod proficiency;
mod requirements;

pub use discovery::{SkillEvent, apply_event};
pub use learn::{LearnContext, learn_met};
pub use mastery::{mastery_fill, train_skill};
pub use proficiency::{
    PROFICIENCY_PERCENT_PER_LEVEL, effective_stats, proficiency_bonus, proficiency_progress,
    record_weapon_hits, skill_family_attack,
};
pub use requirements::{RequirementUnmet, check_requirements};

#[cfg(test)]
mod tests;
