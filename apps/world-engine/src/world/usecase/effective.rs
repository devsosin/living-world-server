//! 장비·무기 숙련을 반영한 캐릭터 능력치: 전투 참가·회복 최대치·스냅샷이 모두 이 값을 쓴다.

use living_world_domain::attributes::Attributes;
use living_world_rules::skill;

use crate::world::types::WorldState;

/// `job.stats_at(level) + Σ 장비 bonus` 에 무기 숙련 보정을 얹은 능력치.
pub(in crate::world) fn stats(state: &WorldState) -> Attributes {
    skill::effective_stats(&state.character, &state.catalog.items)
}
