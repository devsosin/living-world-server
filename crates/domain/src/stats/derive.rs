//! 스탯 → 능력치 식 (design/33 "능력치와 식", D-128 C 뼈대 + D-138 체감·상한). 순수 함수, 정수 연산이다.

use super::BaseStats;
use crate::attributes::Attributes;
use crate::item::WeaponType;

/// 치명타 확률 점근 40%: 단위는 1/100 %p (basis point).
const CRIT_ASYMPTOTE_BP: u64 = 4_000;
/// 치명타 식의 반감 상수: `(민첩 − 6) ÷ (민첩 − 6 + 60)`.
const CRIT_HALF: u64 = 60;
/// 치명타가 시작되는 민첩.
const CRIT_FREE_AGILITY: u32 = 6;
/// 치명타 확률 하드 상한 45% (점근 + 단련·무기 보정 후).
pub const MAX_CRIT_BASIS_POINTS: u32 = 4_500;
/// 이동 속도 배율 상한 (%).
pub const MAX_MOVE_SPEED: u32 = 125;
/// 공격 속도 배율 상한 (%), 민첩 부분과 숙련 부분의 합에 거는 공유 상한 (D-135).
pub const MAX_ATTACK_SPEED: u32 = 125;

/// 스탯 합계와 무기 계열에서 능력치 6종을 만든다 (장비·패시브·퍼센트 보정 전).
/// `weapon` 이 `None` 이면 맨손(힘)이다.
pub fn derive(stats: BaseStats, weapon: Option<WeaponType>) -> Attributes {
    Attributes {
        max_hp: 20u32.saturating_add(stats.vitality.saturating_mul(6)),
        max_mp: 6u32.saturating_add(stats.intellect.saturating_mul(3)),
        attack: 2u32.saturating_add(main_stat(stats, weapon)),
        defense: stats.strength.saturating_add(stats.vitality) / 3,
        accuracy: 2u32.saturating_add(stats.agility),
        evasion: stats.agility,
    }
}

/// 공격력의 주 스탯: 검 = 힘, 단검·활 = (힘+민첩)÷2, 지팡이 = 지능×2÷3, 맨손 = 힘.
pub fn main_stat(stats: BaseStats, weapon: Option<WeaponType>) -> u32 {
    match weapon {
        Some(WeaponType::Dagger | WeaponType::Bow) => {
            stats.strength.saturating_add(stats.agility) / 2
        }
        Some(WeaponType::Staff) => u32::try_from(u64::from(stats.intellect) * 2 / 3).unwrap_or(0),
        Some(WeaponType::Sword) | None => stats.strength,
    }
}

/// 치명타 확률 (1/100 %p) = `40 × (민첩 − 6) ÷ (민첩 − 6 + 60)`%. 민첩 6 이하는 0, 점근 40%.
pub fn crit_basis_points(agility: u32) -> u32 {
    let over = u64::from(agility.saturating_sub(CRIT_FREE_AGILITY));
    let value = CRIT_ASYMPTOTE_BP * over / (over + CRIT_HALF);
    u32::try_from(value).unwrap_or(0).min(MAX_CRIT_BASIS_POINTS)
}

/// 전투 이동 속도 배율(%) = `100 + floor(25 × 민첩 ÷ (민첩 + 25))`, 상한 125.
pub fn move_speed_percent(agility: u32) -> u32 {
    let agility = u64::from(agility);
    let bonus = u32::try_from(25 * agility / (agility + 25)).unwrap_or(0);
    (100 + bonus).min(MAX_MOVE_SPEED)
}

/// 공격 속도의 민첩 부분(%p) = `floor(20 × 민첩 ÷ (민첩 + 40))`.
pub fn attack_speed_agi_part(agility: u32) -> u32 {
    let agility = u64::from(agility);
    u32::try_from(20 * agility / (agility + 40)).unwrap_or(0)
}

/// 공격 속도의 숙련 부분(%p) = `(숙련 단계 − 1) × 계수`. 계수는 계열마다 다르다: 단검 3·검 2·활 1·지팡이 1·맨손 0 (D-135 가설).
/// 단계 0(숙련 기록 없음)과 1 은 0 이다.
pub fn attack_speed_mastery_part(weapon: Option<WeaponType>, mastery_level: u32) -> u32 {
    let per_level = match weapon {
        Some(WeaponType::Dagger) => 3,
        Some(WeaponType::Sword) => 2,
        Some(WeaponType::Bow | WeaponType::Staff) => 1,
        None => 0,
    };
    mastery_level.saturating_sub(1).saturating_mul(per_level)
}

/// 공격 속도 배율(%) =`min(125, 100 + 민첩 부분 + 숙련 부분)`. 두 부분의 합에 공유 상한이 걸린다.
pub fn attack_speed_percent(agility: u32, mastery_part: u32) -> u32 {
    let sum = 100u32
        .saturating_add(attack_speed_agi_part(agility))
        .saturating_add(mastery_part);
    sum.min(MAX_ATTACK_SPEED)
}

/// 스태미나 최대치 = `60 + 5 × 체력` (걷기 단련 가산 전). 체력 8 이 지금과 같은 100 이다.
pub fn stamina_max(vitality: u32) -> u32 {
    60u32.saturating_add(vitality.saturating_mul(5))
}
