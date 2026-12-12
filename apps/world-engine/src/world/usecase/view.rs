//! 상태를 응답 모양으로 읽는 도우미: 가능한 행동, 진행 중 이동.

use living_world_domain::time::{GameTime, Position};
use living_world_protocol::{ActionId, Movement};
use living_world_rules::actions::{ActionContext, ActionOption, ArmyOption, available_actions};
use living_world_rules::movement::current_move;
use living_world_rules::state::Engagement;

use crate::world::types::WorldState;

/// 이 엔진이 지금 처리하는 행동 중, 지금 요청할 수 있는 것 (중복 없이 후보 순서대로).
pub(super) fn available_ids(state: &WorldState, now: GameTime) -> Vec<ActionId> {
    let context = ActionContext {
        map: &state.map,
        character: &state.character,
        army: &state.army,
        pending: &state.pending,
        engagement: Engagement::Free,
        battle: None,
        now,
    };
    let mut ids = Vec::new();
    for option in available_actions(&context) {
        if let Some(id) = supported_id(&option)
            && !ids.contains(&id)
        {
            ids.push(id);
        }
    }
    ids
}

/// 후보 → 행동 ID. 열람·전투·부대 관리는 아직 이 엔진이 받지 않으므로 `None`.
fn supported_id(option: &ActionOption) -> Option<ActionId> {
    match option {
        ActionOption::Move { .. } => Some(ActionId::MoveToLocation),
        ActionOption::CancelMove => Some(ActionId::CancelMove),
        ActionOption::Army(ArmyOption::EnlistPending { .. })
        | ActionOption::Army(ArmyOption::ReleasePending { .. })
        | ActionOption::Army(ArmyOption::Replace { .. })
        | ActionOption::Army(ArmyOption::ReleaseUnit { .. })
        | ActionOption::View(_)
        | ActionOption::Combat(_) => None,
    }
}

/// 이동 중이면 그 이동, 아니면 (정지 포함) `None`.
pub(super) fn movement_view(state: &WorldState) -> Option<Movement> {
    if !matches!(state.character.position, Position::OnRoute { .. }) {
        return None;
    }
    let plan = current_move(&state.map, &state.character.position).ok()?;
    Some(Movement {
        route: plan.route,
        from: plan.from,
        to: plan.to,
        started_at_seconds: plan.departed_at,
        arrives_at_seconds: plan.arrives_at,
    })
}
