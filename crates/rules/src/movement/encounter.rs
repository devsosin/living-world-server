//! 도착 시 조우 판정 (난수는 인자).

use living_world_domain::ids::EncounterTableId;

use super::constants::ENCOUNTER_PERCENT_PER_DANGER;
use super::types::MovePlan;
use crate::probability::clamp_probability;
use crate::random::RandomSource;

/// 도착 시 조우가 일어나면 쓸 조우 테이블을 돌려준다. 테이블이 없으면 난수를 쓰지 않고 `None`.
pub fn roll_encounter(plan: &MovePlan, rng: &mut impl RandomSource) -> Option<EncounterTableId> {
    let table = plan.arrival_encounter_table.as_ref()?;
    let chance = clamp_probability(
        f64::from(u32::from(plan.arrival_danger) * ENCOUNTER_PERCENT_PER_DANGER) / 100.0,
    );
    (rng.next_unit() < chance).then(|| table.clone())
}
