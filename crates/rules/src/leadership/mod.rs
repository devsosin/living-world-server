//! 통솔 규칙 (design/34 H-2, D-162): 군대와 함께 치른 전투의 성과로 오르내리는 숨은 값 `0~100` 의 갱신과,
//! 유닛 종류별 효과(λ·s 비례), 거친 단계 `tier`(경계 ±2 히스테리시스). 순수 계산이다: 저장·접속 판정·전투 기록 읽기는 엔진이 한다.
//!
//! 값은 어디에도 내보내지 않는다 (단계 번호만). 오래 싸우지 않아도 줄지 않고(휴지 감쇠 없음), 순수 군대 규모 보너스는 없다 (소유자 2026-12-18).

mod constants;
mod effects;
mod tier;
mod update;

pub use constants::{COMBAT_POWER_CAP_PERMILLE, TIER_COUNT};
pub use effects::{
    CommandKind, apply_power, bond_gain_percent, defeat_morale_loss, flee_scale, kind_of,
    led_scale, power_bonus_permille, summon_cap_bonus, upkeep_gain,
};
pub use tier::{next_tier, tier_of};
pub use update::{BattleDigest, BattleResult, apply_battle, enemy_key, level_factor};

#[cfg(test)]
mod tests;
