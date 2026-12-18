//! 단련(활동 패시브) 규칙 (design/33 "단련", D-125 A). 순수 계산이다.
//!
//! 정의표는 `living_world_domain::character::PASSIVES`, 카운터는 `PassiveCounters`(걷기·맷집)와
//! `WeaponProficiency`(무기 숙련)다. 이 모듈은 카운터를 올리는 한 곳(`record_*`)과 효과 계산(`passive_effects`)을 가진다.
//! 단련은 수련(스탯 +1, `training`)과 분리되어 능력치에 작은 보정만 더한다.

mod effects;
mod progress;
mod record;

pub use effects::{
    ATTACK_ACCURACY_PERCENT_CAP, CRIT_BASIS_POINTS_CAP, DEFENSE_FLAT_CAP, MAX_HP_PERCENT_CAP,
    PROFICIENCY_PERCENT_PER_LEVEL, PassiveEffects, capped_crit_basis_points, passive_bonus,
    passive_effects,
};
pub use progress::{PassiveProgress, passive_phrase, passive_progress};
pub use record::{PassiveUp, record_hits_taken, record_walk, record_weapon_hits};

#[cfg(test)]
mod tests;
