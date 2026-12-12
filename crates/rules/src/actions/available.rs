//! 상태별 후보 목록 조립.

use living_world_domain::time::Position;

use super::army::army_options;
use super::combat::combat_options;
use super::exploration::{info_views, move_options, stopped_options};
use super::types::{ActionContext, ActionOption};
use crate::movement::Stop;
use crate::state::Engagement;

/// 지금 가능한 행동 후보. 같은 상태면 항상 같은 순서의 같은 목록이다.
///
/// - 전투 중: 전투 후보만 (이동 거부, 열람 제외). 내용은 `combat.rs`.
/// - 이동 중: `CancelMove` 와 열람만 (새 이동 거부).
/// - 경로 위 정지: 경로 양 끝으로의 이동, 지점 이동, 열람.
/// - 지도 위 지점: 지점 이동과 열람 (장소로는 지점 이동으로 간다).
/// - 그 외(노드): 이동 가능한 인접 장소, 지점 이동, 열람.
/// - 전투 중이 아니면 부대 후보(`army.rs`)가 열람 앞에 붙는다.
pub fn available_actions(ctx: &ActionContext<'_>) -> Vec<ActionOption> {
    if ctx.engagement == Engagement::InCombat {
        return combat_options(ctx);
    }
    let mut options = Vec::new();
    match &ctx.character.position {
        Position::OnRoute { .. } | Position::OnPath { .. } => {
            options.push(ActionOption::CancelMove);
        }
        stopped @ Position::StoppedOnRoute { .. } => {
            if let Some(stop) = Stop::of(stopped) {
                options.extend(stopped_options(ctx.map, &stop));
            }
            options.push(ActionOption::MovePoint);
        }
        Position::AtPoint { .. } => options.push(ActionOption::MovePoint),
        Position::AtNode { location } => {
            options.extend(move_options(ctx.map, location));
            options.push(ActionOption::MovePoint);
        }
    }
    options.extend(army_options(ctx));
    options.extend(info_views());
    options
}
