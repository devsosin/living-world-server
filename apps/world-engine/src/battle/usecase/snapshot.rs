//! 재접속한 구독자에게 줄 현재 전투 스냅샷.

use living_world_protocol::BattleMessage;
use tokio::sync::oneshot;

use crate::battle::repository::{BattleRegistry, Message};

/// 월드에 진행 중인 전투가 있으면 그 스냅샷 (`seq` 없는 전투 메시지). 없으면 `None`.
pub(crate) async fn snapshot(registry: &BattleRegistry, world_id: &str) -> Option<BattleMessage> {
    let handle = registry.get(world_id)?;
    let (reply, answer) = oneshot::channel();
    handle.inbox.send(Message::Snapshot { reply }).await.ok()?;
    answer.await.ok()
}
