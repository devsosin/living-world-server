//! 전투 입력 접수: 전투를 찾고, 틱 루프에 맡겨 검증·적용 틱을 받는다.

use living_world_protocol::{BattleActionAccepted, BattleActionRequest, ErrorCode};
use tokio::sync::oneshot;

use super::reject::reject;
use crate::battle::repository::{BattleRegistry, Message};
use crate::world::{Seat, WorldError};

/// 입력을 검증해 다음 틱에 적용하도록 접수한다. 전투가 없거나 `battle_id` 가 다르면 `BATTLE_NOT_FOUND`.
pub(in crate::battle) async fn submit(
    world_id: &str,
    seat: impl Into<Seat>,
    registry: &BattleRegistry,
    request: BattleActionRequest,
) -> Result<BattleActionAccepted, WorldError> {
    let seat: Seat = seat.into();
    let store = seat.store();
    let battle_id = request.battle_id;
    // 남의 전투에는 입력할 수 없다: 요청자의 캐릭터가 그 전투를 치르고 있어야 한다 (남의 전투는 없는 것처럼 답한다).
    let (actor, fighting) = seat
        .run(|state| (state.roster.active(), state.battle))
        .await?;
    let handle = registry
        .get(world_id, battle_id)
        .filter(|handle| fighting == Some(battle_id) && handle.members.contains(&actor));
    let Some(handle) = handle else {
        return Err(reject(store, ErrorCode::BattleNotFound, "진행 중인 전투가 아니다").await);
    };
    let (reply, answer) = oneshot::channel();
    let message = Message::Input {
        actor,
        request,
        reply,
    };
    // 보내거나 받는 도중 전투가 끝났다: 끝난 전투다.
    let outcome = match handle.inbox.send(message).await {
        Ok(()) => answer.await.unwrap_or(Err(ErrorCode::BattleEnded)),
        Err(_) => Err(ErrorCode::BattleEnded),
    };
    match outcome {
        Ok(accepted) => Ok(accepted),
        Err(code) => Err(reject(store, code, "전투 입력이 거절됐다").await),
    }
}
