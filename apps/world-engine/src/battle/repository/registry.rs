//! 월드마다 진행 중인 전투들의 손잡이. 틱 루프 태스크가 상태를 소유하고, 밖은 메시지만 보낸다.
//! 전투는 월드에 여러 개가 동시에 돌 수 있고(캐릭터는 한 번에 하나), 공동 전투는 소유자(멤버)가 여럿이다.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

use living_world_protocol::{
    BattleActionAccepted, BattleActionRequest, BattleId, BattleMessage, ErrorCode,
};
use tokio::sync::{mpsc, oneshot};

/// 틱 루프 태스크에 보내는 메시지.
#[derive(Debug)]
pub(in crate::battle) enum Message {
    /// `actor` 캐릭터가 낸 입력: 검증 뒤 다음 틱에 적용한다.
    Input {
        actor: u64,
        request: BattleActionRequest,
        reply: oneshot::Sender<Result<BattleActionAccepted, ErrorCode>>,
    },
    /// 한 캐릭터의 접속 여부가 바뀌었다: 끊기면 그 캐릭터만 자동 조종을 켜고, 다시 접속하면 끈다.
    Presence { character: u64, present: bool },
    /// 재접속한 `viewer` 캐릭터용 현재 스냅샷.
    Snapshot {
        viewer: u64,
        reply: oneshot::Sender<BattleMessage>,
    },
}

/// 진행 중 전투 하나에 메시지를 보내는 손잡이.
#[derive(Debug, Clone)]
pub(in crate::battle) struct BattleHandle {
    pub battle_id: BattleId,
    /// 이 전투를 치르는 캐릭터들 (소유자).
    pub members: Vec<u64>,
    pub inbox: mpsc::Sender<Message>,
}

/// 월드 ID → 진행 중 전투들. 복제해도 같은 표를 가리킨다.
#[derive(Debug, Clone, Default)]
pub struct BattleRegistry {
    active: Arc<Mutex<HashMap<String, Vec<BattleHandle>>>>,
    /// 접속을 추적하는가: 아니면(직접 전투를 시작하는 시험·헤드리스 사용) 멤버는 늘 접속 중인 것으로 본다.
    tracking: bool,
}

impl BattleRegistry {
    pub fn new() -> BattleRegistry {
        BattleRegistry::default()
    }

    /// 접속을 추적하는 레지스트리: 접속이 끊긴 캐릭터의 전투 유닛은 자동 조종으로 돈다 (D-017).
    pub fn tracking_presence() -> BattleRegistry {
        BattleRegistry {
            tracking: true,
            ..BattleRegistry::default()
        }
    }

    /// 접속을 추적하는가 (전투를 시작할 때 접속하지 않은 멤버를 자동 조종으로 시작할지 정한다).
    pub(in crate::battle) fn tracks_presence(&self) -> bool {
        self.tracking
    }

    /// 캐릭터의 연결이 열렸다 (첫 연결): 진행 중인 전투가 있으면 그 캐릭터의 자동 조종을 끈다.
    pub async fn connected(&self, world_id: &str, character: u64) {
        self.notify(world_id, character, true).await;
    }

    /// 캐릭터의 마지막 연결이 닫혔다: 진행 중인 전투가 있으면 그 캐릭터를 자동 조종으로 넘긴다.
    pub async fn disconnected(&self, world_id: &str, character: u64) {
        self.notify(world_id, character, false).await;
    }

    async fn notify(&self, world_id: &str, character: u64, present: bool) {
        if let Some(handle) = self.of_character(world_id, character) {
            // 전투가 방금 끝났으면 받는 쪽이 없다: 할 일이 없다.
            let _ = handle
                .inbox
                .send(Message::Presence { character, present })
                .await;
        }
    }

    /// 월드의 `battle_id` 전투.
    pub(in crate::battle) fn get(
        &self,
        world_id: &str,
        battle_id: BattleId,
    ) -> Option<BattleHandle> {
        self.lock()
            .get(world_id)?
            .iter()
            .find(|handle| handle.battle_id == battle_id)
            .cloned()
    }

    /// 월드에서 `character` 가 치르는 전투.
    pub(in crate::battle) fn of_character(
        &self,
        world_id: &str,
        character: u64,
    ) -> Option<BattleHandle> {
        self.lock()
            .get(world_id)?
            .iter()
            .find(|handle| handle.members.contains(&character))
            .cloned()
    }

    /// 월드에 진행 중인 전투가 있는가.
    pub fn is_idle(&self, world_id: &str) -> bool {
        self.lock().get(world_id).is_none_or(Vec::is_empty)
    }

    /// 같은 번호의 전투가 없고 멤버 중 누구도 다른 전투 중이 아닐 때만 등록한다.
    pub(in crate::battle) fn insert(&self, world_id: &str, handle: BattleHandle) -> bool {
        let mut active = self.lock();
        let battles = active.entry(world_id.to_owned()).or_default();
        let taken = battles.iter().any(|other| {
            other.battle_id == handle.battle_id
                || other
                    .members
                    .iter()
                    .any(|member| handle.members.contains(member))
        });
        if taken {
            return false;
        }
        battles.push(handle);
        true
    }

    /// 끝난 전투를 지운다.
    pub(in crate::battle) fn remove(&self, world_id: &str, battle_id: BattleId) {
        let mut active = self.lock();
        if let Some(battles) = active.get_mut(world_id) {
            battles.retain(|handle| handle.battle_id != battle_id);
        }
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<String, Vec<BattleHandle>>> {
        // 표 조작이 짧은 복사뿐이라 poison 이어도 그대로 쓸 수 있다.
        self.active
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}
