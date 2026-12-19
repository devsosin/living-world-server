//! 운영 조작 (SRV-78, D-194): 월드 일시정지·재개. 월드 액터 안에서 한 번에 처리해 중간 상태가 보이지 않는다.
//! 일시정지는 월드 시계를 멈춘다: 게임 시각이 가지 않으니 예약 작업(스케줄러)도 만기가 오지 않고, 재개하면 멈춘 자리에서 이어진다(따라잡기 없음).
//! 진행 중인 전투는 게임 시간을 쓰지 않으므로 끝까지 진행하고, 새 행동·채팅만 `WORLD_PAUSED` 로 거절한다.

use living_world_domain::event::EventState;
use living_world_domain::ids::EventId;
use living_world_domain::time::GameTime;
use living_world_protocol::ErrorCode;

use crate::clock::Clock;
use crate::world::errors::WorldError;
use crate::world::faction;
use crate::world::types::WorldState;

/// 일시정지를 건다: 새 요청을 거절하고 시계를 멈춘다. 이미 멈춰 있으면 그대로.
pub(crate) fn pause(state: &mut WorldState, clock: &dyn Clock) {
    state.paused = true;
    clock.pause();
}

/// 일시정지를 푼다. 전투가 진행 중이면 시계는 전투가 끝날 때(`finish_battle`) 다시 흐른다.
pub(crate) fn resume(state: &mut WorldState, clock: &dyn Clock) {
    state.paused = false;
    if state.battle.is_none() && !state.engaging {
        clock.resume();
    }
}

/// 새 행동·채팅의 입구 검사: 일시정지 중이면 `WORLD_PAUSED`.
pub(in crate::world) fn ensure_running(state: &WorldState) -> Result<(), WorldError> {
    if state.paused {
        return Err(WorldError::rejected(
            ErrorCode::WorldPaused,
            "운영자가 월드를 잠시 멈췄다. 곧 다시 열린다",
            state.state_version,
        ));
    }
    Ok(())
}

/// 세계 사건을 취소한다 (SRV-78): 끝나지 않은 사건만, 결과 없이.
///
/// # Errors
/// 사건이 없거나 이미 끝났을 때 `Err(그 상태)`.
pub(crate) fn cancel_event(
    state: &mut WorldState,
    id: &EventId,
    now: GameTime,
) -> Result<(), Option<EventState>> {
    faction::cancel_event(state, id, now).map(|_| ())
}
