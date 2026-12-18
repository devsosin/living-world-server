//! 플레이어 캐릭터: 자원·성장·스킬·인벤토리.

mod classes;
mod codex;
pub mod codex_table;
mod constants;
mod discovery;
mod dungeon_run;
mod effective;
mod exploration;
mod growth;
mod hidden;
mod job;
mod leadership;
mod learn;
mod level;
mod mastery;
mod passive;
mod progression;
mod skill;
mod stamina;
mod trail;
mod training;
mod training_def;
mod training_stage;
mod types;

pub use classes::{ClassDef, ClassKind, ClassRequirement, class_def};
pub use codex::Codex;
pub use constants::{BASE_STAMINA_MAX, MAX_LEVEL, POINTS_PER_LEVEL};
pub use discovery::{DISCOVERIES, DiscoveryCondition, SkillDiscovery};
pub use dungeon_run::{BossKills, DungeonCooldown, DungeonRun, RunStatus};
pub use effective::ProficiencyBonus;
pub use exploration::{ChainGauge, Exploration, SpecialOffer};
pub use growth::JobGrowth;
pub use hidden::{HIDDEN_POINTS_PER_STAT, HiddenProgress};
pub use job::Job;
pub use leadership::{Leadership, RECENT_BATTLE_KEYS};
pub use learn::{LearnCondition, LearnCounter, SkillLearn};
pub use level::{exp_for_level, level_for_exp};
pub use mastery::{
    DiscoveryCounters, MASTERY_THRESHOLDS, MAX_MASTERY, SkillProgress, WeaponProficiency,
    level_for_counter,
};
pub use passive::{
    PASSIVES, PassiveCounters, PassiveDef, PassiveKind, RUN_WALKING_PERCENT, SECONDS_PER_DAY,
    TOUGHNESS_BATTLE_CAP, WALKING_DAILY_CAP_MINUTES,
};
pub use progression::AllocateError;
pub use skill::{Skill, SkillKind, SkillTier, StatKind, StatRequirement};
pub use stamina::Stamina;
pub use trail::TrailProgress;
pub use training::{StatTraining, Training};
pub use training_def::{PROGRESS_SCALE, TrainingDef, TrainingSource, training_def};
pub use training_stage::{StageAffinity, TrainingStage};
pub use types::{Character, ExpGain};

#[cfg(test)]
mod tests;
