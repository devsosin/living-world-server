//! 틱 루프 태스크: 고정 간격으로 `rules::step` 을 부르고 프레임을 내며, 끝나면 월드에 확정한다.

use std::sync::Arc;
use std::time::Duration;

use living_world_protocol::{
    BattleEndInfo, BattleMessage, BattleReplay, BattleResult, BattleStartInfo,
};
use living_world_rules::battle::{BattleError, BattleSetup, BattleState};
use living_world_storage::BattleRecordStore;
use tokio::runtime::{Handle, RuntimeFlavor};
use tokio::sync::mpsc;
use tokio::task::block_in_place;
use tokio::time::{Instant, MissedTickBehavior, interval_at};

use super::state::{Advance, Session};
use crate::battle::constants::{LARGE_BATTLE_UNITS, SLOW_TICK_RATIO};
use crate::battle::record::{Finished, save};
use crate::battle::repository::{BattleRegistry, Message};
use crate::battle::types::{BattleReport, EndHook};
use crate::clock::Clock;
use crate::world::{WorldState, WorldStore, current_battle_place, finish_battle};

/// 태스크가 끝날 때 월드에 확정하는 데 필요한 것들.
pub(in crate::battle) struct Context {
    /// 다시 보기 기록 저장소와 시드 로그용 시작 설정 (SRV-151).
    pub records: Arc<dyn BattleRecordStore>,
    pub setup: BattleSetup,
    pub world_id: String,
    pub store: WorldStore,
    pub clock: Arc<dyn Clock>,
    pub registry: BattleRegistry,
    pub on_end: Option<EndHook>,
}

/// 틱 루프를 띄운다 (tokio 런타임 안에서 부른다). 연결된 구독자가 없어도 상한 틱까지 돌아 끝난다.
pub(in crate::battle) fn spawn(
    state: BattleState,
    start: &BattleStartInfo,
    inbox: mpsc::Receiver<Message>,
    context: Context,
    absent: bool,
) {
    let period = Duration::from_millis(u64::from(start.tick_ms));
    let mut session = Session::new(state);
    if absent {
        // 접속자가 없을 때 시작한 전투는 처음부터 자동 조종이다.
        session.set_present(false);
    }
    tokio::spawn(run(session, inbox, period, context));
}

async fn run(
    mut session: Session,
    mut inbox: mpsc::Receiver<Message>,
    period: Duration,
    context: Context,
) {
    let mut ticker = interval_at(Instant::now() + period, period);
    // 늦은 틱을 몰아서 따라잡지 않는다: 틱 간격이 클라이언트 보간의 전제다.
    ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let end = loop {
        tokio::select! {
            _ = ticker.tick() => match advance(&mut session, period) {
                Ok(Advance { frame, end }) => {
                    context.store.publish_battle(BattleMessage::BattleFrame(frame));
                    if let Some(end) = end {
                        break end;
                    }
                }
                Err(error) => {
                    tracing::error!(%error, "전투 틱 실패: 무승부로 끝낸다");
                    break aborted(&session);
                }
            },
            message = inbox.recv() => match message {
                Some(message) => answer(&mut session, message),
                None => break aborted(&session),
            },
        }
    };
    conclude(session, end, context).await;
}

fn answer(session: &mut Session, message: Message) {
    // 받는 쪽이 끊겼어도 입력은 이미 쌓였거나 거절됐다.
    match message {
        Message::Input { request, reply } => {
            let _ = reply.send(session.submit(&request));
        }
        Message::Presence { present } => session.set_present(present),
        Message::Snapshot { reply } => {
            let _ = reply.send(session.snapshot());
        }
    }
}

/// 규칙이 판정을 내지 못하고 끝난 전투 (정상 경로에서는 일어나지 않는다): 보상 없는 무승부.
fn aborted(session: &Session) -> BattleEndInfo {
    let state = session.state();
    BattleEndInfo {
        battle_id: state.battle_id.into(),
        tick: state.tick,
        result: BattleResult::Draw,
        tamed: Vec::new(),
        unit_records: Vec::new(),
        place: None,
        replay_available: false,
    }
}

/// 레지스트리에서 빼고, `battle_ended` 이벤트·종료 훅·시계 재개를 한 액터 작업으로 확정한다.
async fn conclude(session: Session, mut end: BattleEndInfo, context: Context) {
    let Context {
        records,
        setup,
        world_id,
        store,
        clock,
        registry,
        on_end,
    } = context;
    registry.remove(&world_id, end.battle_id);
    let (state, replay) = session.into_parts();
    end.replay_available = save_record(
        &records, &world_id, &store, &clock, setup, &state, replay, &end,
    )
    .await;
    let report = BattleReport {
        end: end.clone(),
        state,
    };
    let apply = move |world: &mut WorldState| {
        if let Some(hook) = on_end {
            hook(world, &report);
        }
    };
    if finish_battle(&store, clock, end, apply).await.is_err() {
        tracing::error!(world = %world_id, "전투 종료를 월드에 확정하지 못했다");
    }
}

/// 다시 보기 기록을 저장한다. 실패하거나 상한을 넘으면 `false` 이고 전투 결과에는 영향이 없다.
async fn save_record(
    records: &Arc<dyn BattleRecordStore>,
    world_id: &str,
    store: &WorldStore,
    clock: &Arc<dyn Clock>,
    setup: BattleSetup,
    state: &BattleState,
    replay: BattleReplay,
    end: &BattleEndInfo,
) -> bool {
    let place = current_battle_place(store).await.unwrap_or_default();
    let finished = Finished {
        world_id: world_id.to_owned(),
        ended_at_ms: i64::try_from(clock.now().server_time_ms).unwrap_or(i64::MAX),
        rule_version: state.rule_version(),
        setup,
        commands: state.command_log().to_vec(),
        replay,
        end: end.clone(),
        place,
    };
    save(records.as_ref(), finished).await
}

/// 틱 하나를 진행한다. 큰 전투는 워커를 막지 않게 `block_in_place` 안에서 돌리고, 느리면 경고한다.
fn advance(session: &mut Session, period: Duration) -> Result<Advance, BattleError> {
    let units = session.state().units.len();
    let started = Instant::now();
    let advanced = if should_offload(units, Handle::current().runtime_flavor()) {
        block_in_place(|| session.advance())
    } else {
        session.advance()
    };
    let spent = started.elapsed();
    if spent.as_secs_f64() > period.as_secs_f64() * SLOW_TICK_RATIO {
        tracing::warn!(
            units,
            spent_ms = spent.as_millis() as u64,
            "전투 틱이 느리다"
        );
    }
    advanced
}

/// 큰 전투이고 다중 스레드 런타임일 때만 `block_in_place` 를 쓴다 (단일 스레드 런타임에서는 패닉한다).
fn should_offload(units: usize, flavor: RuntimeFlavor) -> bool {
    units >= LARGE_BATTLE_UNITS && flavor == RuntimeFlavor::MultiThread
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_large_battles_on_a_multi_thread_runtime_are_offloaded() {
        assert!(should_offload(
            LARGE_BATTLE_UNITS,
            RuntimeFlavor::MultiThread
        ));
        assert!(!should_offload(
            LARGE_BATTLE_UNITS - 1,
            RuntimeFlavor::MultiThread
        ));
        assert!(!should_offload(2_000, RuntimeFlavor::CurrentThread));
    }
}
