//! Chief 결정 소식 (`chief_action`): 확정된 행동 중 세계에 보이는 것(정찰·공격·보급·협상)만 알린다.

use living_world_domain::ids::{FactionId, RegionId};
use living_world_protocol::{ChiefActionKind, EventBody};
use living_world_rules::chief::ChiefAction;

use super::state::Politics;
use super::text::{self, Names};
use crate::world::types::WorldState;
use crate::world::usecase::emit::emit;

/// 확정한 Chief 행동을 이벤트로 남긴다 (`Wait` 는 소식이 아니다).
pub(super) fn announce(state: &mut WorldState, faction: &FactionId, action: &ChiefAction) {
    let (kind, target) = match action {
        ChiefAction::Scout { target } => (ChiefActionKind::Scout, Some(target)),
        ChiefAction::Attack { target } => (ChiefActionKind::Attack, Some(target)),
        ChiefAction::Negotiate { target } => (ChiefActionKind::Negotiate, Some(target)),
        ChiefAction::Supply { .. } => (ChiefActionKind::Supply, None),
        ChiefAction::Wait => return,
    };
    // 정찰·공격은 상대 세력의 영토가 겨냥점이다.
    let region = match kind {
        ChiefActionKind::Scout | ChiefActionKind::Attack => {
            target.and_then(|target| first_territory(&state.politics, target))
        }
        _ => None,
    };
    let names = Names {
        regions: &state.map.regions,
        factions: &state.politics.factions,
    };
    let line = text::chief_action(names, faction, kind, target, region.as_ref());
    emit(
        state,
        line,
        EventBody::ChiefAction {
            faction: faction.clone(),
            action: kind,
            region,
        },
    );
}

fn first_territory(politics: &Politics, owner: &FactionId) -> Option<RegionId> {
    politics
        .territories
        .iter()
        .find(|t| &t.controller == owner)
        .map(|t| t.region.clone())
}
