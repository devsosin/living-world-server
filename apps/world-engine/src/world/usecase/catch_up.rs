//! 재시작 따라잡기 (D-009): 복원한 상태에서 `now` 까지 밀린 예약 작업을 만기 순으로 처리한다.
//! 서비스를 열기 전에 액터를 띄우지 않은 상태에서 부른다.

use living_world_domain::time::GameTime;

use super::settle::settle_due;
use crate::world::types::WorldState;

/// 따라잡기 결과 요약 (로그용).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CatchUpReport {
    pub events_added: u64,
    pub state_version_before: u64,
    pub state_version_after: u64,
}

/// `now` 까지 만기가 된 작업을 일반 확정 경로로 처리한다. 이동은 도착·조우 판정까지 진행하고, 조우가 나와도
/// 전투는 시작하지 않는다(조우 상태로 남아 접속한 플레이어가 이어 간다: 부재중 자동 전투를 만들지 않는다).
/// 같은 저장본·같은 `now` 면 같은 결과다 (난수는 저장된 시드 상태에서 이어진다).
pub fn catch_up(state: &mut WorldState, now: GameTime) -> CatchUpReport {
    let seq_before = state.events.last_seq().0;
    let version_before = state.state_version.0;
    // 전투 연결을 잠시 떼어 조우가 상태로만 남게 한다.
    let engage = state.engage.take();
    state.catching_up = true;
    settle_due(state, now);
    state.catching_up = false;
    state.engage = engage;
    state.engaging = false;
    CatchUpReport {
        events_added: state.events.last_seq().0 - seq_before,
        state_version_before: version_before,
        state_version_after: state.state_version.0,
    }
}
