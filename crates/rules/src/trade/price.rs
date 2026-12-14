//! 매입 비율과 매입가 (design/23): 기준가의 40%, 상인의 흥정 숙련 1당 +2%p, 최대 50%.

use living_world_domain::character::{Character, Job};
use living_world_domain::ids::SkillId;

/// 기본 매입 비율(%).
pub const SELL_PERCENT_BASE: u32 = 40;

/// 상인 `haggling` 숙련 1단계당 오르는 %p.
pub const SELL_PERCENT_PER_HAGGLING: u32 = 2;

/// 매입 비율 상한(%).
pub const SELL_PERCENT_MAX: u32 = 50;

/// 이 캐릭터가 팔 때의 매입 비율(%). 흥정은 상인 직업 전용이다(D-036): 직업이 상인이 아니면 숙련이
/// 있어도 기본 비율이다.
pub fn sell_percent(character: &Character) -> u32 {
    let mastery = (character.job == Job::Merchant)
        .then(|| character.mastery_of(&SkillId::new("haggling")))
        .flatten()
        .unwrap_or(0);
    SELL_PERCENT_BASE
        .saturating_add(mastery.saturating_mul(SELL_PERCENT_PER_HAGGLING))
        .min(SELL_PERCENT_MAX)
}

/// 기준가 `value` 짜리 `count` 개의 매입가: 합계에서 한 번 버림한다 (사고팔아 금화가 늘지 않게).
pub fn sell_price(value: u32, count: u32, percent: u32) -> u64 {
    u64::from(value) * u64::from(count) * u64::from(percent) / 100
}
