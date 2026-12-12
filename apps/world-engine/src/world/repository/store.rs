//! 월드 액터: 한 태스크가 상태를 소유하고 mailbox 의 작업을 도착 순서대로 하나씩 실행한다.

use tokio::sync::{mpsc, oneshot};

use crate::world::constants::MAILBOX_CAPACITY;
use crate::world::errors::WorldError;
use crate::world::types::WorldState;

type Job = Box<dyn FnOnce(&mut WorldState) + Send>;

/// 액터에 작업을 보내는 손잡이. 복제해도 같은 액터를 가리킨다.
#[derive(Debug, Clone)]
pub struct WorldStore {
    mailbox: mpsc::Sender<Job>,
}

impl WorldStore {
    /// 상태를 액터에게 넘기고 태스크를 띄운다 (tokio 런타임 안에서 부른다).
    pub fn spawn(mut state: WorldState) -> WorldStore {
        let (mailbox, mut inbox) = mpsc::channel::<Job>(MAILBOX_CAPACITY);
        tokio::spawn(async move {
            while let Some(job) = inbox.recv().await {
                job(&mut state);
            }
        });
        WorldStore { mailbox }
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
}
