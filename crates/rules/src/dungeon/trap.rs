//! 함정 방: 해제 시도(성공률 식)와 무시.

use super::constants::{
    TRAP_BASE_CHANCE, TRAP_CHANCE_MAX, TRAP_CHANCE_MIN, TRAP_CHANCE_PER_EVASION,
    TRAP_CHANCE_PER_MASTERY, TRAP_DAMAGE_PERCENT,
};

/// 플레이어의 선택 (`resolve_trap.choice`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrapChoice {
    Attempt,
    Ignore,
}

/// 함정 결과. 사망 위험은 없다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrapOutcome {
    /// 해제에 성공해 소량의 보상이 나온다.
    Disarmed,
    /// 실패해 피해를 입는다 (HP 1 밑으로 내려가지 않는다).
    Failed { damage: u32 },
    /// 보상 없이 피해 없이 지나간다.
    Ignored,
}

/// 해제 성공률: `clamp(0.5 + 정찰 숙련 × 0.08 + 회피 보정, 0.1, 0.95)`. 정찰 미발견이면 숙련 0.
pub fn trap_success_chance(scouting_mastery: Option<u32>, evasion: u32) -> f64 {
    let chance = TRAP_BASE_CHANCE
        + TRAP_CHANCE_PER_MASTERY * f64::from(scouting_mastery.unwrap_or(0))
        + TRAP_CHANCE_PER_EVASION * f64::from(evasion);
    chance.clamp(TRAP_CHANCE_MIN, TRAP_CHANCE_MAX)
}

/// 선택과 `[0, 1)` 난수로 함정을 판정한다. `roll < chance` 이면 성공이다.
pub fn resolve_trap(
    choice: TrapChoice,
    chance: f64,
    roll: f64,
    hp: u32,
    max_hp: u32,
) -> TrapOutcome {
    match choice {
        TrapChoice::Ignore => TrapOutcome::Ignored,
        TrapChoice::Attempt if roll < chance => TrapOutcome::Disarmed,
        TrapChoice::Attempt => {
            let damage = (max_hp * TRAP_DAMAGE_PERCENT / 100).min(hp.saturating_sub(1));
            TrapOutcome::Failed { damage }
        }
    }
}
