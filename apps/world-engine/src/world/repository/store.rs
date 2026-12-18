//! 월드 액터: 한 태스크가 상태를 소유하고 mailbox 의 작업을 도착 순서대로 하나씩 실행한다.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use living_world_protocol::{BattleMessage, ErrorCode};
use tokio::sync::{Notify, broadcast, mpsc, oneshot};

use crate::world::constants::{BATTLE_CHANNEL_CAPACITY, MAILBOX_CAPACITY};
use crate::world::errors::WorldError;
use crate::world::persist::Persister;
use crate::world::repository::ClientSignal;
use crate::world::roster::{Caller, Roster};
use crate::world::types::WorldState;

/// `battle_owner` 가 비었음을 뜻하는 값 (캐릭터 번호는 이 값이 될 수 없다).
const NO_BATTLE_OWNER: u64 = u64::MAX;

type Job = Box<dyn FnOnce(&mut WorldState) + Send>;

/// 액터에 작업을 보내는 손잡이. 복제해도 같은 액터를 가리킨다.
#[derive(Debug, Clone)]
pub struct WorldStore {
    mailbox: mpsc::Sender<Job>,
    wake: Arc<Notify>,
    battle: broadcast::Sender<BattleMessage>,
    /// 지금 전투 중인 캐릭터 (`NO_BATTLE_OWNER` 면 없음). 전투 프레임을 그 캐릭터의 연결에만 보내는 데 쓴다.
    battle_owner: Arc<AtomicU64>,
    signal: ClientSignal,
}

impl WorldStore {
    /// 상태를 액터에게 넘기고 태스크를 띄운다 (tokio 런타임 안에서 부른다).
    pub fn spawn(state: WorldState) -> WorldStore {
        WorldStore::spawn_with(state, None)
    }

    /// `spawn` 에 영속 손잡이를 더한다: 작업 하나가 끝날 때마다 새 이벤트와 상태를 저장 대기열에 넣는다.
    pub fn spawn_with(mut state: WorldState, persister: Option<Persister>) -> WorldStore {
        let signal = state.signal.clone();
        let (mailbox, mut inbox) = mpsc::channel::<Job>(MAILBOX_CAPACITY);
        tokio::spawn(async move {
            if let Some(persister) = &persister {
                persister.record(&state);
            }
            while let Some(job) = inbox.recv().await {
                job(&mut state);
                // 작업이 다른 캐릭터를 올려 뒀어도 작업 사이에는 늘 기본 캐릭터가 활성이다 (저장·시계가 그 캐릭터를 따른다).
                state.focus_primary();
                if let Some(persister) = &persister {
                    persister.record(&state);
                }
            }
        });
        WorldStore {
            mailbox,
            wake: Arc::new(Notify::new()),
            battle: broadcast::channel(BATTLE_CHANNEL_CAPACITY).0,
            battle_owner: Arc::new(AtomicU64::new(NO_BATTLE_OWNER)),
            signal,
        }
    }

    /// 전투 프레임·스냅샷을 연결된 구독자에게 보낸다 (`seq` 없음, 재전송 없음; 틱 루프는 `battle` 모듈이 낸다).
    pub fn publish_battle(&self, message: BattleMessage) {
        // 구독자가 없으면 보낼 곳이 없을 뿐이다.
        let _ = self.battle.send(message);
    }

    /// 전투 중인 캐릭터를 적는다 (`None` 은 전투 끝).
    pub fn set_battle_owner(&self, owner: Option<u64>) {
        self.battle_owner
            .store(owner.unwrap_or(NO_BATTLE_OWNER), Ordering::Release);
    }

    /// 지금 전투 중인 캐릭터.
    pub fn battle_owner(&self) -> Option<u64> {
        match self.battle_owner.load(Ordering::Acquire) {
            NO_BATTLE_OWNER => None,
            owner => Some(owner),
        }
    }

    /// 앞으로 나오는 전투 메시지의 구독.
    pub fn subscribe_battle(&self) -> broadcast::Receiver<BattleMessage> {
        self.battle.subscribe()
    }

    /// 클라이언트 신호를 남긴다 (요청·WebSocket 프레임이 올 때마다, design/34 D-144).
    pub fn touch(&self) {
        self.signal.touch();
    }

    /// 예약 작업이 바뀌었음을 스케줄러에 알린다 (알림은 하나까지 쌓인다).
    pub fn wake(&self) {
        self.wake.notify_one();
    }

    /// 스케줄러가 `wake` 를 기다린다.
    pub async fn woken(&self) {
        self.wake.notified().await;
    }

    /// 상태를 바꿀 수 있는 작업을 순서대로 실행하고 결과를 받는다. 작업은 `await` 을 하지 않는다
    /// (동기 클로저) — AI·네트워크 대기 중에 액터를 잡고 있지 않기 위해서다.
    ///
    /// # Errors
    /// 액터가 멈췄으면 `WorldError::Unavailable`.
    pub async fn run<R, F>(&self, work: F) -> Result<R, WorldError>
    where
        R: Send + 'static,
        F: FnOnce(&mut WorldState) -> R + Send + 'static,
    {
        let (reply, answer) = oneshot::channel();
        let job: Job = Box::new(move |state| {
            // 받는 쪽이 끊겼어도 상태 변경은 이미 끝났다.
            let _ = reply.send(work(state));
        });
        self.mailbox
            .send(job)
            .await
            .map_err(|_| WorldError::Unavailable)?;
        answer.await.map_err(|_| WorldError::Unavailable)
    }

    /// `run` 과 같되, 요청자(`caller`)가 만질 캐릭터를 소유 검사로 정해 그 캐릭터를 활성으로 올린 뒤 작업을 돌린다.
    /// `requested` 가 없으면 요청자의 첫 캐릭터다. 소유 검사와 작업이 한 액터 작업이라 그 사이에 소유가 바뀌지 않는다.
    ///
    /// # Errors
    /// 다른 사람의 캐릭터면 `FORBIDDEN`, 캐릭터가 없으면 `TARGET_NOT_FOUND`, 액터가 멈췄으면 `WorldError::Unavailable`.
    pub async fn run_for<R, F>(
        &self,
        caller: Caller,
        requested: Option<u64>,
        work: F,
    ) -> Result<R, WorldError>
    where
        R: Send + 'static,
        F: FnOnce(&mut WorldState) -> R + Send + 'static,
    {
        self.run(move |state| {
            let id = state
                .roster
                .resolve(&caller, requested)
                .map_err(|error| error.rejection(state.state_version))?;
            state.activate(id);
            Ok(work(state))
        })
        .await?
    }

    /// `run` 과 같되, 이미 정해진 캐릭터(스케줄러·전투 런타임 같은 서버 안쪽 호출)를 활성으로 올린다. 소유는 보지 않는다.
    ///
    /// # Errors
    /// 명부에 없는 캐릭터면 `FORBIDDEN`, 액터가 멈췄으면 `WorldError::Unavailable`.
    pub async fn run_as<R, F>(&self, character: u64, work: F) -> Result<R, WorldError>
    where
        R: Send + 'static,
        F: FnOnce(&mut WorldState) -> R + Send + 'static,
    {
        self.run(move |state| {
            if !state.activate(character) {
                return Err(WorldError::rejected(
                    ErrorCode::Forbidden,
                    "명부에 없는 캐릭터다",
                    state.state_version,
                ));
            }
            Ok(work(state))
        })
        .await?
    }

    /// `run` 과 같되, 진행 중인 조우·전투의 캐릭터를 활성으로 올린다 (전투 런타임은 월드당 하나라 호출자가 캐릭터를 모른다).
    ///
    /// # Errors
    /// 액터가 멈췄으면 `WorldError::Unavailable`.
    pub async fn run_battle<R, F>(&self, work: F) -> Result<R, WorldError>
    where
        R: Send + 'static,
        F: FnOnce(&mut WorldState) -> R + Send + 'static,
    {
        self.run(move |state| {
            let focus = Roster::battle_focus(&state.roster);
            state.activate(focus);
            work(state)
        })
        .await
    }
}
