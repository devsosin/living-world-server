//! 조우 → 전투: 조우가 생기면 알림을 보내고, 시작 태스크가 월드에서 참가자를 모아 전투를 띄운다.

mod launch;
pub(in crate::world::usecase) mod setup;
pub(in crate::world::usecase) mod variants;

use crate::world::types::WorldState;

pub(crate) use launch::spawn as spawn_launcher;

/// 조우가 막 기록됐다: 전투로 이을 월드면 시작 요청을 줄에 세운다 (전투 시작 전까지 월드 행동은 거절된다).
/// 여러 캐릭터의 조우가 겹쳐도 각자 줄에 서고, 시작 태스크가 차례로 처리한다.
pub(super) fn request(state: &mut WorldState) {
    let active = state.roster.active();
    if let Some(notify) = &state.engage {
        state.engaging = true;
        state.roster.queue_launch(active);
        notify.notify_one();
    }
}
