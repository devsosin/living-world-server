//! 입력 → `rules` 명령, `rules` 거부 사유 → 오류 코드. 단방향이며 I/O 가 없다.

use living_world_rules::battle::{Ability, BattleCommand, CommandError, Vec2};

use super::input::BattleInput;
use crate::error::ErrorCode;

impl BattleInput {
    /// 코어(`rules`)가 받는 명령으로 바꾼다. 형태 검사(`validate_shape`)는 따로 한다.
    /// 알 수 없는 스킬 ID(테이밍 ID 포함)는 `InvalidAction`.
    pub fn to_rules_command(&self) -> Result<BattleCommand, ErrorCode> {
        match self {
            BattleInput::MoveUnit { to } => Ok(BattleCommand::MoveUnit {
                to: Vec2::new(to.x, to.y),
            }),
            BattleInput::UseSkill {
                skill_id,
                target_id,
            } => Ability::parse_skill(skill_id)
                .map(|skill| BattleCommand::UseSkill {
                    skill,
                    target: *target_id,
                })
                .ok_or(ErrorCode::InvalidAction),
            BattleInput::Tame { target_id } => Ok(BattleCommand::Tame { target: *target_id }),
            BattleInput::SetAuto => Ok(BattleCommand::ResumeAuto),
        }
    }
}

impl From<CommandError> for ErrorCode {
    fn from(error: CommandError) -> ErrorCode {
        match error {
            CommandError::BattleEnded => ErrorCode::BattleEnded,
            CommandError::NotPlayerUnit => ErrorCode::NotPlayerUnit,
            CommandError::NotEnoughMp => ErrorCode::NotEnoughMp,
            CommandError::OnCooldown => ErrorCode::OnCooldown,
            CommandError::OutOfRange => ErrorCode::OutOfRange,
            CommandError::InvalidTarget => ErrorCode::TargetNotFound,
            CommandError::InvalidSkill => ErrorCode::InvalidAction,
            CommandError::NotTameable => ErrorCode::NotTameable,
            CommandError::RequirementNotMet { .. } => ErrorCode::SkillRequirementNotMet,
            CommandError::WeaponRequired { .. } => ErrorCode::SkillWeaponRequired,
        }
    }
}
