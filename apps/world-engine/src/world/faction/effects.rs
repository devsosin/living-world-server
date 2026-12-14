//! 사건 종결이 세력·영토에 남기는 결과 (D-008: 위험도·경비병·통제권). 국경전은 전쟁(`world::war`)이 따로 반영한다.

use living_world_domain::event::{EventOutcome, WorldEvent, template};

use super::constants::{SETBACK_GARRISON_LOSS, SETBACK_STABILITY_LOSS};
use super::state::Politics;

/// 국경전이 아닌 사건의 결과를 반영한다: 적대 사건을 못 막으면 그 지역의 안정도·경비병이 줄어든다.
pub(super) fn apply(politics: &mut Politics, event: &WorldEvent, outcome: EventOutcome) {
    let hostile = template(&event.template.0).is_some_and(|t| t.hostile);
    if hostile
        && outcome != EventOutcome::Success
        && let Some(territory) = politics.territory_mut(&event.region)
    {
        territory.shift_stability(-SETBACK_STABILITY_LOSS);
        territory.garrison = territory.garrison.saturating_sub(SETBACK_GARRISON_LOSS);
    }
}
