//! 이동 수단 와이어 값.

use living_world_rules::movement::MovementMode;
use serde::{Deserialize, Serialize};

/// 이동 수단. 요청에서 생략하면 `walk` 다. `run` 은 계약에만 있고 서버 구현은 SRV-44 다
/// (스태미나가 바닥나면 이동 중 걷기로 자동 전환, 조우 확률은 걷기와 같다, D-005 A).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MoveMode {
    #[default]
    Walk,
    Run,
}

impl From<MovementMode> for MoveMode {
    fn from(mode: MovementMode) -> MoveMode {
        match mode {
            MovementMode::Walk => MoveMode::Walk,
            MovementMode::Run => MoveMode::Run,
        }
    }
}

/// 서버가 아직 지원하지 않는 이동 수단 (`run`, SRV-44 전까지).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnsupportedMode(pub MoveMode);

impl TryFrom<MoveMode> for MovementMode {
    type Error = UnsupportedMode;

    fn try_from(mode: MoveMode) -> Result<MovementMode, UnsupportedMode> {
        match mode {
            MoveMode::Walk => Ok(MovementMode::Walk),
            MoveMode::Run => Err(UnsupportedMode(mode)),
        }
    }
}
