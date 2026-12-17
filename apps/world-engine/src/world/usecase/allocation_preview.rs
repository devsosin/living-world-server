//! 스탯 배분 미리보기: 스탯마다 1포인트를 썼을 때 능력치 6종을 계산만 하고 상태는 바꾸지 않는다.

use living_world_domain::stats::STAT_IDS;
use living_world_protocol::{AllocationPreview, StatAllocationPreview};
use living_world_rules::attributes::allocation_effects;
use living_world_rules::skill::proficiency_bonus;

use crate::world::errors::WorldError;
use crate::world::repository::WorldStore;

/// 배분 확정(`allocate_stat`)과 같은 식(`allocation_effects`)을 쓴다. `state_version`·작업 큐·시계·
/// 회복분은 건드리지 않는다 (최대치 계산에 현재 HP 가 쓰이지 않는다).
pub(in crate::world) async fn allocation_preview(
    store: &WorldStore,
) -> Result<AllocationPreview, WorldError> {
    store
        .run(|state| {
            let weapon = state.character.weapon_type(&state.catalog.items);
            let proficiency = proficiency_bonus(&state.character, weapon);
            let stats = STAT_IDS
                .into_iter()
                .map(|stat| StatAllocationPreview {
                    stat,
                    attributes: allocation_effects(
                        &state.character,
                        &state.catalog.items,
                        proficiency,
                        stat,
                        1,
                    ),
                })
                .collect();
            AllocationPreview {
                unspent_points: state.character.unspent_points,
                stats,
                state_version: state.state_version,
            }
        })
        .await
}
