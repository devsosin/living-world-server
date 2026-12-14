//! 월드마다 진행 중인 전투 하나의 손잡이. 틱 루프 태스크가 상태를 소유하고, 밖은 메시지만 보낸다.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

use living_world_protocol::{
    BattleActionAccepted, BattleActionRequest, BattleId, BattleMessage, ErrorCode,
};
use tokio::sync::{mpsc, oneshot};

use super::presence::Presence;

/// 틱 루프 태스크에 보내는 메시지.
#[derive(Debug)]
pub(in crate::battle) enum Message {
    /// 검증 뒤 다음 틱에 적용할 입력.
    Input {
        request: BattleActionRequest,
        reply: oneshot::Sender<Result<BattleActionAccepted, ErrorCode>>,
    },
    /// 접속 여부가 바뀌었다: 모두 끊기면 자동 조종을 켜고, 다시 접속하면 끈다.
    Presence { present: bool },
    /// 재접속용 현재 스냅샷.
    Snapshot {
        reply: oneshot::Sender<BattleMessage>,
    },
}

/// 진행 중 전투 하나에 메시지를 보내는 손잡이.
#[derive(Debug, Clone)]
pub(in crate::battle) struct BattleHandle {
    pub battle_id: BattleId,
    pub inbox: mpsc::Sender<Message>,
}

/// 월드 ID → 진행 중 전투. 복제해도 같은 표를 가리킨다.
#[derive(Debug, Clone, Default)]
pub struct BattleRegistry {
    active: Arc<Mutex<HashMap<String, BattleHandle>>>,
    presence: Presence,
}

impl BattleRegistry {
    pub fn new() -> BattleRegistry {
        BattleRegistry::default()
    }

    /// 접속자 수를 추적하는 레지스트리: 접속이 끊긴 월드의 전투는 자동 조종으로 돈다 (D-017).
    pub fn tracking_presence() -> BattleRegistry {
        BattleRegistry {
            presence: Presence::tracked(),
            ..BattleRegistry::default()
        }
    }

    /// 이 월드에 접속자가 없는가 (추적 중일 때만).
    pub(in crate::battle) fn is_absent(&self, world_id: &str) -> bool {
        self.presence.is_absent(world_id)
    }

    /// 연결 하나가 열렸다: 진행 중인 전투가 있으면 자동 조종을 끈다.
    /// 이 월드의 첫 연결이면 `true`.
    pub async fn connected(&self, world_id: &str) -> bool {
        let first = self.presence.join(world_id);
        if first {
            self.notify(world_id, true).await;
        }
        first
    }

    /// 연결 하나가 닫혔다: 마지막 연결이면 진행 중인 전투를 자동 조종으로 넘긴다.
    /// 마지막 연결이면 `true`.
    pub async fn disconnected(&self, world_id: &str) -> bool {
        let last = self.presence.leave(world_id);
        if last {
            self.notify(world_id, false).await;
        }
        last
    }

    async fn notify(&self, world_id: &str, present: bool) {
        if let Some(handle) = self.get(world_id) {
            // 전투가 방금 끝났으면 받는 쪽이 없다: 할 일이 없다.
            let _ = handle.inbox.send(Message::Presence { present }).await;
        }
    }

    pub(in crate::battle) fn get(&self, world_id: &str) -> Option<BattleHandle> {
        self.lock().get(world_id).cloned()
    }

    /// 월드에 전투가 없을 때만 등록한다.
    pub(in crate::battle) fn insert(&self, world_id: &str, handle: BattleHandle) -> bool {
        let mut active = self.lock();
        if active.contains_key(world_id) {
            return false;
        }
        active.insert(world_id.to_owned(), handle);
        true
    }

    /// 끝난 전투를 지운다 (다른 전투가 이미 들어와 있으면 건드리지 않는다).
    pub(in crate::battle) fn remove(&self, world_id: &str, battle_id: BattleId) {
        let mut active = self.lock();
        if active
            .get(world_id)
            .is_some_and(|h| h.battle_id == battle_id)
        {
            active.remove(world_id);
        }
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<String, BattleHandle>> {
        // 표 조작이 짧은 복사뿐이라 poison 이어도 그대로 쓸 수 있다.
        self.active
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}
