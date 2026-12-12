//! 이동 수단 와이어 값.

use living_world_rules::movement::MovementMode;
use serde::{Deserialize, Serialize};

/// 이동 수단. 요청에서 생략하면 `walk` 다. PHASE 0 은 `walk` 만 받는다 (달리기·탈것은 SRV-25).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MoveMode {
    #[default]
    Walk,
}

impl From<MovementMode> for MoveMode {
    fn from(mode: MovementMode) -> MoveMode {
        match mode {
            MovementMode::Walk => MoveMode::Walk,
        }
    }
}

impl From<MoveMode> for MovementMode {
    fn from(mode: MoveMode) -> MovementMode {
        match mode {
            MoveMode::Walk => MovementMode::Walk,
        }
    }
}
