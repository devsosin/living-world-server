//! 패배 처리: 사망 없음. 성문으로 후송하고 HP 를 일부 회복하며 경험치를 잃는다 (레벨은 내려가지 않는다).

use living_world_domain::time::Position;
use living_world_rules::battle::{DefeatPenalty, experience_after_defeat};

use super::super::effective;
use crate::world::types::WorldState;

/// 부대 부상은 `roster::sync` 가 기록으로 이미 반영했다.
pub(super) fn apply(state: &mut WorldState, penalty: &DefeatPenalty) {
    let max_hp = effective::stats(state).max_hp;
    let character = &mut state.character;
    character.position = Position::AtNode {
        location: state.home.clone(),
    };
    character.hp = recovered_hp(max_hp, penalty.hp_recovery_ratio);
    let exp = u32::try_from(character.exp).unwrap_or(u32::MAX);
    let kept = experience_after_defeat(exp, 0, penalty.experience_loss_ratio);
    character.lose_exp(u64::from(exp - kept));
}

/// 최대 HP 의 비율만큼 (최소 1) 회복한 HP.
fn recovered_hp(max_hp: u32, ratio: f64) -> u32 {
    ((f64::from(max_hp) * ratio).floor() as u32).clamp(1, max_hp.max(1))
}
