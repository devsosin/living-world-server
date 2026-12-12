//! 전술 프리셋 3종 데이터 표 (수치는 가설, design/05).

use living_world_domain::unit::Tactic;

use super::data::{AutoPolicy, TargetRule};
use crate::battle::constants::{
    ATTACK_PROTECT_PLAYER_BELOW, BALANCED_PROTECT_PLAYER_BELOW, RETREAT_BELOW_ATTACK,
    RETREAT_BELOW_BALANCED, RETREAT_BELOW_RETREAT, RETREAT_ENGAGE_DISTANCE,
    RETREAT_PROTECT_PLAYER_BELOW,
};

impl AutoPolicy {
    /// 프리셋이 뜻하는 기본 정책.
    pub fn preset(tactic: Tactic) -> AutoPolicy {
        match tactic {
            Tactic::Attack => AutoPolicy {
                target: TargetRule::LowestHp,
                retreat_below: RETREAT_BELOW_ATTACK,
                engage_distance: None,
                protect_player_below: ATTACK_PROTECT_PLAYER_BELOW,
            },
            Tactic::Balanced => AutoPolicy {
                target: TargetRule::Nearest,
                retreat_below: RETREAT_BELOW_BALANCED,
                engage_distance: None,
                protect_player_below: BALANCED_PROTECT_PLAYER_BELOW,
            },
            Tactic::Retreat => AutoPolicy {
                target: TargetRule::Nearest,
                retreat_below: RETREAT_BELOW_RETREAT,
                engage_distance: Some(RETREAT_ENGAGE_DISTANCE),
                protect_player_below: RETREAT_PROTECT_PLAYER_BELOW,
            },
        }
    }
}
