//! `rules` 전투 후보 → 프레임 후보. 스킬·포획만 싣고 이동·자동 복귀는 거른다.
//! rules 는 (스킬, 대상) 쌍마다 후보를 만들지만 프레임에는 스킬(포획) 하나당 후보 하나로 묶어 싣는다:
//! 후보 수가 적 수에 비례해 늘면 프레임과 클라이언트 스킬바가 함께 커진다.

use living_world_rules::actions::{ActionOption, Availability, CombatAction, CombatOption};

use super::super::candidate::{BattleActionCandidate, CandidateAction};
use super::super::frame::BattleFrame;
use crate::error::ErrorCode;

impl BattleActionCandidate {
    /// rules 후보 한 개짜리 후보. 전투 후보가 아니거나 항상 가능한 입력이면 `None`.
    pub fn from_rules(option: &ActionOption) -> Option<BattleActionCandidate> {
        let ActionOption::Combat(CombatOption {
            action,
            availability,
        }) = option
        else {
            return None;
        };
        let (action_id, skill_id, target) = match *action {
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
        let targets = match (target, reason) {
            (Some(target), None) => vec![target],
            _ => Vec::new(),
        };
        Some(BattleActionCandidate {
            action_id,
            skill_id,
            targets,
            enabled: reason.is_none(),
            reason,
        })
    }

    /// 같은 스킬(포획) 후보에 다른 대상의 후보를 합친다: 쓸 수 있는 대상만 모으고,
    /// 하나라도 쓸 수 있으면 활성이다. 모두 못 쓰면 사유는 거리 말고 다른 사유를 먼저 보인다
    /// (MP·재사용 대기는 가까이 가도 풀리지 않는다).
    fn merge(&mut self, other: BattleActionCandidate) {
        self.targets.extend(other.targets);
        self.enabled = self.enabled || other.enabled;
        if self.enabled {
            self.reason = None;
        } else if self.reason == Some(ErrorCode::OutOfRange) {
            self.reason = other.reason;
        }
    }

    fn same_ability(&self, other: &BattleActionCandidate) -> bool {
        self.action_id == other.action_id && self.skill_id == other.skill_id
    }
}

impl BattleFrame {
    /// `available_actions`(rules) 가 돌려준 후보로 프레임의 후보를 채운다: 스킬(포획) 하나당 후보 하나.
    pub fn with_available_actions(mut self, options: &[ActionOption]) -> BattleFrame {
        let mut merged: Vec<BattleActionCandidate> = Vec::new();
        for candidate in options.iter().filter_map(BattleActionCandidate::from_rules) {
            match merged.iter_mut().find(|c| c.same_ability(&candidate)) {
                Some(existing) => existing.merge(candidate),
                None => merged.push(candidate),
            }
        }
        self.available_actions = merged;
        self
    }
}
