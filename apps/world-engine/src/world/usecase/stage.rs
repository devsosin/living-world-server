//! 수련 단계의 창 (design/35, D-153 A): 스냅샷의 `training_window` 와 레벨이 구간을 넘을 때의 `training_window_closed`.
//! 창은 단계 장소에 있고 레벨이 구간 안일 때만 열린다. 판정은 `rules::training` 이 하고 여기는 상태를 읽어 잇는다.

use living_world_domain::time::Position;
use living_world_protocol::{EventBody, LevelRange, TrainingWindowCloseReason, TrainingWindowView};
use living_world_rules::training::{
    TrainingStage, closed_by_level, hidden_phrase, hidden_tier, window_at,
};

use super::emit::emit;
use crate::world::types::WorldState;

/// 정착지에 멈춰 있을 때의 장소 ID (이동·던전·전투 중이면 `None`).
pub(super) fn location(state: &WorldState) -> Option<&str> {
    if state.travel.is_some() || state.character.dungeon_run.is_some() || state.battle.is_some() {
        return None;
    }
    match &state.character.position {
        Position::AtNode { location } => Some(location.0.as_str()),
        _ => None,
    }
}

/// 스냅샷 `character.training_window`.
pub(super) fn view(state: &WorldState) -> Option<TrainingWindowView> {
    let window = window_at(
        &state.catalog.training_stages,
        location(state),
        state.character.level,
    )?;
    let tier = hidden_tier(&state.character, window.stage);
    Some(TrainingWindowView {
        stage_id: window.stage.id.clone(),
        open: window.open,
        level_range: LevelRange {
            min: window.stage.level_min,
            max: window.stage.level_max,
        },
        hidden_tier: tier,
        hidden_phrase: hidden_phrase(tier).to_owned(),
    })
}

/// 레벨이 `before` 에서 지금 레벨로 오른 직후에 부른다: 구간을 넘은 단계마다 `training_window_closed` 를 남긴다.
pub(super) fn level_changed(state: &mut WorldState, before: u32) {
    let after = state.character.level;
    let closed: Vec<TrainingStage> = state
        .catalog
        .training_stages
        .iter()
        .filter(|stage| closed_by_level(stage, before, after))
        .cloned()
        .collect();
    for stage in closed {
        emit(
            state,
            "수련 창이 닫혔다. 이미 쌓은 단련은 그대로 남는다.".to_owned(),
            EventBody::TrainingWindowClosed {
                stage_id: stage.id,
                reason: TrainingWindowCloseReason::Level,
            },
        );
    }
}
