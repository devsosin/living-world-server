//! 경로 미리보기: 목적지까지의 꺾은선 경로·소요 시간을 계산만 하고 상태는 바꾸지 않는다.

use std::sync::Arc;

use living_world_protocol::{ErrorCode, PathPreview, PathPreviewQuery, PathView};
use living_world_rules::movement::{MovementMode, plan_free_move, plan_redirect};
use living_world_rules::state::Engagement;

use super::settle::settle_due;
use super::stamina;
use crate::clock::Clock;
use crate::world::errors::WorldError;
use crate::world::repository::WorldStore;

/// `move_to_point` 와 같은 길찾기(`plan_free_move`)로 경로를 계산한다. `state_version`·작업 큐·시계는
/// 건드리지 않는다 (만기가 지난 작업을 따라잡는 것은 스냅샷 조회와 같다).
pub(in crate::world) async fn path_preview(
    store: &WorldStore,
    clock: Arc<dyn Clock>,
    query: PathPreviewQuery,
) -> Result<PathPreview, WorldError> {
    store
        .run(move |state| {
            let now = clock.now().game_time;
            settle_due(state, now);
            let mode = MovementMode::from(query.mode);
            let character = stamina::character_at(state, now);
            // 이동 중이면 지금 보간 지점에서 계획한다 (`move_to_point` 와 같은 규칙).
            match &state.travel {
                Some(current) => plan_redirect(
                    &state.map,
                    &character,
                    current,
                    Engagement::Free,
                    query.target(),
                    mode,
                    now,
                ),
                None => plan_free_move(
                    &state.map,
                    &character,
                    Engagement::Free,
                    query.target(),
                    mode,
                    now,
                ),
            }
            .map(|travel| PathPreview {
                path: PathView::from(&travel.path),
                state_version: state.state_version,
            })
            .map_err(|error| {
                WorldError::rejected(
                    ErrorCode::from(&error),
                    error.to_string(),
                    state.state_version,
                )
            })
        })
        .await?
}
