//! 전쟁 준비: 병력 편성, 플레이어 기여 → 전력 보정, 단계별 난수 시드. 모두 순수 함수다.

use super::constants::{MAX_BOOST_PERCENT, PHASE_SEED_MIX};
use super::types::{Squad, UnitClass};

const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

/// `troops` 명을 `split`(병종, 비율 %) 대로 분대로 나눈다. 분대 ID 는 `first_id` 부터 이어 붙고,
/// 비율에서 남는 병력(반올림)은 첫 분대에 얹는다. 병력이 0 인 분대는 만들지 않는다.
pub fn muster(first_id: u32, troops: u32, split: &[(UnitClass, u32)]) -> Vec<Squad> {
    let mut sizes: Vec<u32> = split
        .iter()
        .map(|&(_, percent)| {
            u32::try_from(u64::from(troops) * u64::from(percent) / 100).unwrap_or(0)
        })
        .collect();
    let assigned: u32 = sizes.iter().sum();
    if let Some(first) = sizes.first_mut() {
        *first += troops.saturating_sub(assigned);
    }
    let mut next = first_id;
    let mut squads = Vec::new();
    for (&(class, _), size) in split.iter().zip(sizes) {
        if size > 0 {
            squads.push(Squad::new(next, class, size));
            next += 1;
        }
    }
    squads
}

/// 사건 진행도(플레이어 기여) → 방어측 전력 보정(%): 진행도/목표를 0..=`MAX_BOOST_PERCENT` 로 비례해 눕힌다.
pub fn boost_percent(progress: u32, goal: u32) -> u32 {
    if goal == 0 {
        return 0;
    }
    let scaled = u64::from(progress.min(goal)) * u64::from(MAX_BOOST_PERCENT) / u64::from(goal);
    u32::try_from(scaled).unwrap_or(MAX_BOOST_PERCENT)
}

/// 단계 난수 시드: 월드 시드 + 사건 키 + 단계 번호. 세력 난수나 조우 난수를 쓰지 않으므로
/// 따라잡기로 한꺼번에 처리해도 실시간으로 처리한 것과 같은 결과다.
pub fn phase_seed(world_seed: u64, key: &str, phase: u32) -> u64 {
    let mut hash = FNV_OFFSET ^ world_seed;
    for byte in key.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash ^ PHASE_SEED_MIX.wrapping_mul(u64::from(phase) + 1)
}
