//! 플레이어 캐릭터: 자원·성장·스킬·인벤토리.

mod constants;
mod job;
mod level;
mod progression;
mod skill;
mod types;

pub use job::Job;
pub use level::{exp_for_level, level_for_exp};
pub use skill::{Skill, SkillKind};
pub use types::{Character, ExpGain, Stamina};

#[cfg(test)]
mod tests;
