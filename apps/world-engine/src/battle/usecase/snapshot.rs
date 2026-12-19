//! 재접속한 구독자에게 줄 현재 전투 스냅샷.

use living_world_protocol::BattleMessage;
use tokio::sync::oneshot;

use crate::battle::repository::{BattleRegistry, Message};

/// `character` 가 치르는 진행 중 전투가 있으면 그 캐릭터 몫의 스냅샷 (`seq` 없는 전투 메시지). 없으면 `None`.
pub(crate) async fn snapshot(
    registry: &BattleRegistry,
    world_id: &str,
    character: u64,
) -> Option<BattleMessage> {
    let handle = registry.of_character(world_id, character)?;
    let (reply, answer) = oneshot::channel();
    handle
        .inbox
        .send(Message::Snapshot {
            viewer: character,
            reply,
        })
        .await
        .ok()?;
    answer.await.ok()
}
