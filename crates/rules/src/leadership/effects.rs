//! 종류별 효과 (design/34 H-2): 최대치 × `λ × s`. `λ = 통솔 ÷ 100`, `s = min(1, 지휘 유닛 수 ÷ 지휘 상한)`.
//! 파티의 다른 플레이어와 플레이어 본인에게는 쓰지 않는다 (호출자가 부대 유닛에게만 부른다).

use living_world_domain::unit::UnitKind;

use super::constants::{
    BOND_BONUS, COMBAT_POWER_CAP_PERMILLE, DEFEAT_LOSS_RELIEF, FLEE_BASE, FLEE_RELIEF_HIRED,
    FLEE_RELIEF_TAMED, POWER_HIRED_PERMILLE, POWER_SUMMONED_PERMILLE, POWER_TAMED_PERMILLE,
    SUMMON_CAP_STEPS, UPKEEP_GAIN_BONUS,
};

/// 통솔 효과가 갈리는 유닛 종류.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandKind {
    /// 용병·사병 (고용형).
    Hired,
    /// 포획 몬스터·펫.
    Tamed,
    /// 소환수·언데드: 소환·네크로 직업이 생길 때 켜는 훅이다 (지금은 만들어지지 않는다).
    Summoned,
}

/// `λ × s`: 통솔 값(0~100), 지휘 유닛 수, 지휘 상한에서 구한다 (0~1). 상한이 0 이면 0.
pub fn led_scale(value: f64, units: usize, cap: usize) -> f64 {
    if cap == 0 {
        return 0.0;
    }
    let scale = (units as f64 / cap as f64).min(1.0);
    (value / 100.0).clamp(0.0, 1.0) * scale
}

/// 전투력(attack·defense·accuracy) 보너스 (천분율, 내림). 합산 상한 `COMBAT_POWER_CAP_PERMILLE` (1.15 배).
pub fn power_bonus_permille(kind: CommandKind, led: f64) -> u32 {
    let max = match kind {
        CommandKind::Hired => POWER_HIRED_PERMILLE,
        CommandKind::Tamed => POWER_TAMED_PERMILLE,
        CommandKind::Summoned => POWER_SUMMONED_PERMILLE,
    };
    ((max * led).floor() as u32).min(COMBAT_POWER_CAP_PERMILLE)
}

/// 능력치 하나에 보너스(천분율)를 적용한다 (내림).
pub fn apply_power(stat: u32, bonus_permille: u32) -> u32 {
    let bonus = bonus_permille.min(COMBAT_POWER_CAP_PERMILLE);
    u32::try_from(u64::from(stat) * u64::from(1000 + bonus) / 1000).unwrap_or(u32::MAX)
}

/// 용병·사병의 일일 정산 사기 회복 `5 × (1 + 0.5 λs)` (버림). 다른 종류는 기본값 그대로다.
pub fn upkeep_gain(kind: CommandKind, base: u32, led: f64) -> u32 {
    match kind {
        CommandKind::Hired => (f64::from(base) * (1.0 + UPKEEP_GAIN_BONUS * led)).floor() as u32,
        _ => base,
    }
}

/// 용병·사병의 패배 사기 하락 크기 `10 × (1 − 0.3 λs)` (올림: 줄어도 0 이 되지 않게 보수적으로). 다른 종류는 기본값이다.
pub fn defeat_morale_loss(kind: CommandKind, base: u32, led: f64) -> u32 {
    match kind {
        CommandKind::Hired => (f64::from(base) * (1.0 - DEFEAT_LOSS_RELIEF * led)).ceil() as u32,
        _ => base,
    }
}

/// 아군 도주 보정: 용병·사병 `1.3 − 0.6 λs`(0.7~1.3), 포획 몬스터·펫 `1.3 − 0.8 λs`(0.5~1.3). 소환수·언데드는 사기가 없어 1이다.
pub fn flee_scale(kind: CommandKind, led: f64) -> f64 {
    match kind {
        CommandKind::Hired => FLEE_BASE - FLEE_RELIEF_HIRED * led,
        CommandKind::Tamed => FLEE_BASE - FLEE_RELIEF_TAMED * led,
        CommandKind::Summoned => 1.0,
    }
}

/// 포획 몬스터·펫의 유대감 상승 보너스 (퍼센트 배수, `1 + 0.2 λs`). 다른 종류는 1이다.
pub fn bond_gain_percent(kind: CommandKind, led: f64) -> f64 {
    match kind {
        CommandKind::Tamed => 1.0 + BOND_BONUS * led,
        _ => 1.0,
    }
}

/// 소환수·언데드 동시 소환 상한 보너스 (`λs` 0.2 이상 +1, 0.6 이상 +2, 0.9 이상 +3). 훅이다.
pub fn summon_cap_bonus(led: f64) -> u32 {
    SUMMON_CAP_STEPS.iter().filter(|step| led >= **step).count() as u32
}

/// 부대 유닛 종류에서 통솔 효과 종류를 구한다: 용병·사병은 고용형, 포획 몬스터는 조련형이다.
pub fn kind_of(kind: &UnitKind) -> CommandKind {
    match kind {
        UnitKind::Mercenary | UnitKind::Soldier => CommandKind::Hired,
        UnitKind::CapturedMonster { .. } => CommandKind::Tamed,
    }
}
