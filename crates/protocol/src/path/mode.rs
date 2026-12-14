//! 이동 수단 와이어 값.

use living_world_domain::time::GameTime;
use living_world_rules::movement::MovementMode;
use serde::{Deserialize, Serialize};

/// 이동 수단. 요청에서 생략하면 `walk` 다. 달리기(`run`)는 스태미나를 쓰고 흔적을 놓치기 쉬우며,
/// 스태미나가 바닥나면 이동 중 걷기로 자동 전환된다. 조우 확률은 걷기와 같다 (D-005).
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

impl From<MoveMode> for MovementMode {
    fn from(mode: MoveMode) -> MovementMode {
        match mode {
            MoveMode::Walk => MovementMode::Walk,
            MoveMode::Run => MovementMode::Run,
        }
    }
}

/// 이동 중 수단이 바뀐 까닭 (`move_mode_changed.reason`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MoveModeReason {
    /// 플레이어가 `set_move_mode` 로 바꿨다.
    Player,
    /// 스태미나가 바닥나 서버가 걷기로 돌렸다 (거절 없이 자동 전환, D-005). 바닥난 채 달리기를 켠 요청도 이렇게 답한다.
    StaminaDepleted,
}

/// 앞으로 예정된 수단 전환 (스태미나가 바닥나는 시각의 걷기 전환). 이동 중 스태미나 소모를 표시하는 데 쓴다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModeSwitch {
    /// 전환 게임 시각.
    pub at_seconds: GameTime,
    pub mode: MoveMode,
}
