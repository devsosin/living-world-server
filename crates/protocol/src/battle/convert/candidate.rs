//! `rules` 전투 후보 → 프레임 후보. 스킬·포획만 싣고 이동·자동 복귀는 거른다.

use living_world_rules::actions::{ActionOption, Availability, CombatAction, CombatOption};

use super::super::candidate::{BattleActionCandidate, CandidateAction};
use super::super::frame::BattleFrame;
use crate::error::ErrorCode;

impl BattleActionCandidate {
    /// 프레임에 실을 후보. 전투 후보가 아니거나 항상 가능한 입력이면 `None`.
    pub fn from_rules(option: &ActionOption) -> Option<BattleActionCandidate> {
        let ActionOption::Combat(CombatOption {
            action,
            availability,
        }) = option
        else {
            return None;
        };
        let (action_id, skill_id, target_id) = match *action {
            CombatAction::UseSkill { skill, target } => (
                CandidateAction::UseSkill,
                Some(skill.id().to_owned()),
                target,
            ),
            CombatAction::Tame { target } => (CandidateAction::Tame, None, Some(target)),
            CombatAction::MoveUnit | CombatAction::SetAuto => return None,
        };
        let reason = match *availability {
            Availability::Enabled => None,
            Availability::Disabled(error) => Some(ErrorCode::from(error)),
        };
        Some(BattleActionCandidate {
            action_id,
            skill_id,
            target_id,
            enabled: reason.is_none(),
            reason,
        })
    }
}

impl BattleFrame {
    /// `available_actions`(rules) 가 돌려준 후보로 프레임의 후보를 채운다.
    pub fn with_available_actions(mut self, options: &[ActionOption]) -> BattleFrame {
        self.available_actions = options
            .iter()
            .filter_map(BattleActionCandidate::from_rules)
            .collect();
        self
    }
}
