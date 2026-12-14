//! 플레이어 캐릭터: 자원·성장·스킬·인벤토리.

mod constants;
mod effective;
mod job;
mod level;
mod progression;
mod skill;
mod stamina;
mod types;

pub use constants::BASE_STAMINA_MAX;
pub use effective::ProficiencyBonus;
pub use job::Job;
pub use level::{exp_for_level, level_for_exp};
pub use skill::{Skill, SkillKind};
pub use stamina::Stamina;
pub use types::{Character, ExpGain};

#[cfg(test)]
mod tests;
