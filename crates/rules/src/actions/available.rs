//! 상태별 후보 목록 조립.

use living_world_domain::time::Position;

use super::combat::combat_options;
use super::exploration::{info_views, move_options};
use super::types::{ActionContext, ActionOption};
use crate::state::Engagement;

/// 지금 가능한 행동 후보. 같은 상태면 항상 같은 순서의 같은 목록이다.
///
/// - 전투 중: 전투 후보만 (이동 거부, 열람 제외). 내용은 server#16.
/// - 이동 중: `CancelMove` 와 열람만 (새 이동 거부).
/// - 그 외: 이동 가능한 인접 장소와 열람.
pub fn available_actions(ctx: &ActionContext<'_>) -> Vec<ActionOption> {
    if ctx.engagement == Engagement::InCombat {
        return combat_options(ctx);
    }
    let mut options = Vec::new();
    match &ctx.character.position {
        Position::OnRoute { .. } => options.push(ActionOption::CancelMove),
        Position::AtNode { location } => options.extend(move_options(ctx.map, location)),
    }
    options.extend(info_views());
    options
}
