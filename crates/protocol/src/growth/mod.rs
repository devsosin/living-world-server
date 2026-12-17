//! 직업·무기 숙련·스킬 계약 (design/15 "PHASE 2 계약 초안", design/21).
//!
//! 스킬은 발견형이다(D-035): 이 모듈의 어떤 타입에도 발견 조건·임계 횟수·미발견 스킬 정보가 없다.

mod auto_training;
mod job;
mod skill;
mod training_window;
mod weapon;

pub use auto_training::{AutoTrainingKind, AutoTrainingView, TrainingStopReason};
pub use job::{CharacterJob, ClassOption, StartingWeaponOption};
pub use skill::{MasteryFill, SkillDef, SkillKind, SkillProgress, StatKey};
pub use training_window::{LevelRange, TrainingWindowCloseReason, TrainingWindowView};
pub use weapon::{PassiveView, TrainingView, WeaponProficiency};

#[cfg(test)]
mod tests;
