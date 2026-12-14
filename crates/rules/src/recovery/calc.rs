//! 회복량 계산.

use living_world_domain::time::SECONDS_PER_MINUTE;

/// 분당 ‰ 로 환산하는 분모 (1000 ‰ × 60 초).
const PERMILLE_SECONDS: u64 = 1000 * SECONDS_PER_MINUTE;

/// HP/MP 한 쌍과 최대치.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Vitals {
    pub hp: u32,
    pub mp: u32,
    pub max_hp: u32,
    pub max_mp: u32,
}

/// `permille` 로 `seconds` 게임 초가 지난 뒤의 값 (최대치 × 비율 × 시간, 내림, 최대치에서 멈춘다).
pub fn vitals_after(vitals: Vitals, permille: u32, seconds: u64) -> Vitals {
    Vitals {
        hp: grown(vitals.hp, vitals.max_hp, permille, seconds),
        mp: grown(vitals.mp, vitals.max_mp, permille, seconds),
        ..vitals
    }
}

/// 둘 다 가득 차기까지 걸리는 게임 초 (올림, 이미 가득이면 0, 비율이 0 이면 `None`).
pub fn full_seconds(vitals: Vitals, permille: u32) -> Option<u64> {
    if permille == 0 {
        return None;
    }
    let hp = seconds_to_fill(vitals.hp, vitals.max_hp, permille);
    let mp = seconds_to_fill(vitals.mp, vitals.max_mp, permille);
    Some(hp.max(mp))
}

/// 부대 유닛 한 명의 HP 만 보는 값 (MP 가 없는 유닛은 MP 를 0/0 으로 둔다).
pub fn unit_vitals(hp: u32, max_hp: u32) -> Vitals {
    Vitals {
        hp,
        mp: 0,
        max_hp,
        max_mp: 0,
    }
}

/// 여럿(캐릭터와 부대 유닛)이 모두 가득 차기까지 걸리는 게임 초: 가장 늦게 차는 쪽에 맞춘다.
pub fn slowest_full_seconds(all: &[Vitals], permille: u32) -> Option<u64> {
    all.iter()
        .map(|vitals| full_seconds(*vitals, permille))
        .try_fold(0, |slowest, seconds| seconds.map(|s| s.max(slowest)))
}

fn grown(current: u32, max: u32, permille: u32, seconds: u64) -> u32 {
    let amount = u64::from(max) * u64::from(permille) * seconds / PERMILLE_SECONDS;
    let amount = u32::try_from(amount).unwrap_or(u32::MAX);
    current.saturating_add(amount).min(max)
}

fn seconds_to_fill(current: u32, max: u32, permille: u32) -> u64 {
    let missing = u64::from(max.saturating_sub(current));
    if missing == 0 {
        return 0;
    }
    let per_minute = u64::from(max) * u64::from(permille);
    (missing * PERMILLE_SECONDS).div_ceil(per_minute.max(1))
}
