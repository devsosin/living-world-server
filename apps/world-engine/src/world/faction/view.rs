//! 확정 상태 → 와이어 요약 (스냅샷 `world` 와 사건 이벤트가 같은 모양을 쓴다).

use living_world_domain::EntityId;
use living_world_domain::event::{EventState, WorldEvent, template};
use living_world_protocol::{
    ContributionView, FactionView, TerritoryView, WorldEventId, WorldEventSummary, WorldView,
};

use super::state::Politics;

/// 사건 요약. `viewer` 의 기여가 있으면 `my_contribution` 에 담는다.
pub fn summary(event: &WorldEvent, viewer: EntityId) -> WorldEventSummary {
    let mine = event.contributed_by(viewer);
    WorldEventSummary {
        id: WorldEventId(event.id.0.clone()),
        template: event.template.0.clone(),
        state: wire_state(event.state),
        region_id: event.region.clone(),
        factions: event.factions.clone(),
        title: template(&event.template.0)
            .map_or_else(|| event.template.0.clone(), |t| t.title.to_owned()),
        deadline_game_seconds: event.deadline,
        progress: event.progress_ratio(),
        my_contribution: (mine > 0).then_some(ContributionView { amount: mine }),
    }
}

/// 스냅샷 `world`: 세력·영토·열려 있거나 최근 끝난 사건 (취소·제안 단계는 공개하지 않는다).
pub fn world_view(politics: &Politics, viewer: EntityId) -> WorldView {
    WorldView {
        factions: politics.factions.iter().map(FactionView::from).collect(),
        territories: politics
            .territories
            .iter()
            .map(TerritoryView::from)
            .collect(),
        events: politics
            .events
            .iter()
            .filter(|e| !matches!(e.state, EventState::Proposed | EventState::Cancelled))
            .map(|e| summary(e, viewer))
            .collect(),
    }
}

fn wire_state(state: EventState) -> living_world_protocol::WorldEventState {
    use living_world_protocol::WorldEventState as Wire;
    match state {
        EventState::Proposed => Wire::Proposed,
        EventState::Active => Wire::Active,
        EventState::Resolved => Wire::Resolved,
        EventState::Expired => Wire::Expired,
        EventState::Cancelled => Wire::Cancelled,
    }
}
