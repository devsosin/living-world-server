//! 전투 입력 접수: 전투를 찾고, 틱 루프에 맡겨 검증·적용 틱을 받는다.

use living_world_protocol::{BattleActionAccepted, BattleActionRequest, ErrorCode};
use tokio::sync::oneshot;

use super::reject::reject;
use crate::battle::repository::{BattleRegistry, Message};
use crate::world::{WorldError, WorldStore};

/// 입력을 검증해 다음 틱에 적용하도록 접수한다. 전투가 없거나 `battle_id` 가 다르면 `BATTLE_NOT_FOUND`.
pub(in crate::battle) async fn submit(
    world_id: &str,
    store: &WorldStore,
    registry: &BattleRegistry,
    request: BattleActionRequest,
) -> Result<BattleActionAccepted, WorldError> {
    let Some(handle) = registry
        .get(world_id)
        .filter(|handle| handle.battle_id == request.battle_id)
    else {
        return Err(reject(store, ErrorCode::BattleNotFound, "진행 중인 전투가 아니다").await);
    };
    let (reply, answer) = oneshot::channel();
    let message = Message::Input { request, reply };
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
