//! 전투 입력: `POST /worlds/{world_id}/actions` 본문 (`battle_id` 가 있으면 전투 입력).

use living_world_domain::EntityId;
use living_world_rules::battle::BattleCommand;
use serde::{Deserialize, Serialize};

use super::id::BattleId;
use crate::error::ErrorCode;
use crate::version::IdempotencyKey;

/// 전투 맵 위의 점.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

/// 입력 행동. `action_id` 로 구분한다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "action_id", rename_all = "snake_case")]
pub enum BattleInput {
    /// 플레이어 캐릭터를 목표 지점으로 움직인다 (도착 또는 `set_auto` 전까지 자동 이동을 대체).
    MoveUnit {
        to: Point,
    },
    UseSkill {
        skill_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        target_id: Option<EntityId>,
    },
    Tame {
        target_id: EntityId,
    },
    /// 직접 입력을 끝내고 자동 행동으로 돌아간다.
    SetAuto,
}

impl BattleInput {
    /// 형태 검사 (서버 상태를 보지 않는다): 좌표는 유한한 0 이상 수, 스킬 ID 는 비어 있지 않아야 한다.
    /// 사거리·MP·재사용 대기·전투 존재 여부는 입력 처리(server#16)가 판정한다.
    pub fn validate_shape(&self) -> Result<(), ErrorCode> {
        match self {
            BattleInput::MoveUnit { to } if !is_coordinate(to.x) || !is_coordinate(to.y) => {
                Err(ErrorCode::InvalidAction)
            }
            BattleInput::UseSkill { skill_id, .. } if skill_id.trim().is_empty() => {
                Err(ErrorCode::InvalidAction)
            }
            _ => Ok(()),
        }
    }

    /// 코어(`rules`)가 이미 받는 명령으로 바꾼다. 이동·스킬·테이밍은 server#16 이 코어에
    /// 명령을 더할 때까지 `None`.
    pub fn to_rules_command(&self) -> Option<BattleCommand> {
        match self {
            BattleInput::SetAuto => Some(BattleCommand::ResumeAuto),
            BattleInput::MoveUnit { .. }
            | BattleInput::UseSkill { .. }
            | BattleInput::Tame { .. } => None,
        }
    }
}

fn is_coordinate(value: f64) -> bool {
    value.is_finite() && value >= 0.0
}

/// 전투 입력 요청.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BattleActionRequest {
    pub battle_id: BattleId,
    pub idempotency_key: IdempotencyKey,
    #[serde(flatten)]
    pub input: BattleInput,
}
