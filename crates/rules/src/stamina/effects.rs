//! 걷기 단련과 체력이 스태미나에 주는 효과 (design/33): 최대치 `60 + 5 × 체력 + 걷기 가산`, 달리기 소모 감소.

use living_world_domain::character::Character;
use living_world_domain::stats::stamina_max;

use super::constants::FULL_RUN_DRAIN_PERCENT;
use crate::passive::passive_effects;

/// 캐릭터의 스태미나 최대치: 스탯 합계(장비 가산 제외)의 체력으로 정한 값에 걷기 단련 가산을 더한다.
pub fn stamina_max_of(character: &Character) -> u32 {
    let vitality = character.stat_totals(character.level).vitality;
    stamina_max(vitality).saturating_add(passive_effects(character, None).stamina_max_flat)
}

/// 달리기 소모 배율 (%): 기본 100 에서 걷기 단련의 감소를 뺀다.
pub fn run_drain_percent(character: &Character) -> u32 {
    let reduction = passive_effects(character, None).run_drain_reduction_percent;
    FULL_RUN_DRAIN_PERCENT.saturating_sub(reduction)
}
