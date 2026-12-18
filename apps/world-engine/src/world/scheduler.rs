//! 엔진 안의 스케줄러: 다음 작업의 만기까지 기다렸다가 "만기 작업 처리" 명령을 월드 액터에 제출한다.
//! 상태는 직접 건드리지 않는다. 나중에 scheduler-worker 가 따로 뜨면 이 자리에서 명령만 제출하면 된다.

mod external;
mod party;
mod queue;

use std::sync::Arc;
use std::time::Duration;

use living_world_domain::time::GameTime;
use tokio::time::sleep;

use super::repository::WorldStore;
use super::usecase;
use crate::clock::{Clock, ClockReading};

pub use external::CommandSource;
pub(crate) use party::spawn as spawn_party_ticker;
pub use queue::{JobKind, JobQueue, ScheduledJob};

/// 만기 계산이 0 이어도 최소로 쉬는 시간 (바쁜 대기를 막는다).
const MIN_WAIT: Duration = Duration::from_millis(1);

/// 시계가 멈췄거나 배율이 0 일 때 다시 확인하는 간격.
const IDLE_RECHECK: Duration = Duration::from_secs(1);

/// 만기 작업을 누가 깨우는가.
#[derive(Debug, Default)]
pub enum Scheduler {
    /// 엔진 안 태스크 (기본).
    #[default]
    InProcess,
    /// 바깥 scheduler-worker 가 명령 큐로 깨운다 (엔진은 큐에서 명령을 집어 처리).
    External(CommandSource),
}

/// 설정한 스케줄러를 띄운다 (tokio 런타임 안에서 부른다).
pub fn start(scheduler: Scheduler, store: WorldStore, clock: Arc<dyn Clock>) {
    match scheduler {
        Scheduler::InProcess => spawn(store, clock),
        Scheduler::External(source) => external::spawn(store, clock, source),
    }
}

/// 스케줄러 태스크를 띄운다 (tokio 런타임 안에서 부른다). 월드 액터가 멈추면 끝난다.
pub fn spawn(store: WorldStore, clock: Arc<dyn Clock>) {
    tokio::spawn(async move { run(store, clock).await });
}

async fn run(store: WorldStore, clock: Arc<dyn Clock>) {
    loop {
        let next = match usecase::settle(&store, Arc::clone(&clock)).await {
            Ok(next) => next,
            Err(_) => return,
        };
        match next {
            None => store.woken().await,
            Some(due) => {
                let wait = real_wait(due, clock.now());
                tokio::select! {
                    () = sleep(wait) => {}
                    () = store.woken() => {}
                }
            }
        }
    }
}

/// `due` 까지 기다릴 실제 시간 (게임 초 ÷ 배율).
fn real_wait(due: GameTime, now: ClockReading) -> Duration {
    if !(now.time_scale.is_finite() && now.time_scale > 0.0) {
        return IDLE_RECHECK;
    }
    let seconds = due.seconds_since(now.game_time) as f64 / now.time_scale;
    Duration::from_secs_f64(seconds).max(MIN_WAIT)
}

#[cfg(test)]
mod tests;
