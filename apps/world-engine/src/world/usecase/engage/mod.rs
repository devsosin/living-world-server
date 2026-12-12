//! 조우 → 전투: 조우가 생기면 알림을 보내고, 시작 태스크가 월드에서 참가자를 모아 전투를 띄운다.

mod launch;
mod setup;

pub(crate) use launch::spawn as spawn_launcher;
#[cfg(test)]
pub(in crate::world::usecase) use setup::prepare;

use crate::world::types::WorldState;

/// 조우가 막 기록됐다: 전투로 이을 월드면 시작 요청을 건다 (전투 시작 전까지 월드 행동은 거절된다).
pub(super) fn request(state: &mut WorldState) {
    if let Some(notify) = &state.engage {
        state.engaging = true;
        notify.notify_one();
    }
}
