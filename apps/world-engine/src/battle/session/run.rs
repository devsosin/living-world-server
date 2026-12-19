//! 틱 루프 태스크: 고정 간격으로 `rules::step` 을 부르고 프레임을 내며, 끝나면 월드에 확정한다.

use std::sync::Arc;
use std::time::Duration;

use living_world_protocol::{
    BattleEndInfo, BattleFrame, BattleMessage, BattleResult, BattleStartInfo,
};
use living_world_rules::battle::{BattleError, BattleSetup, BattleState};
use living_world_storage::BattleRecordStore;
use tokio::runtime::{Handle, RuntimeFlavor};
use tokio::sync::mpsc;
use tokio::task::block_in_place;
use tokio::time::{Instant, Interval, MissedTickBehavior, interval_at};

use super::state::{Advance, Session};
use crate::battle::constants::{LARGE_BATTLE_UNITS, SLOW_TICK_RATIO};
use crate::battle::joint::member_reports;
use crate::battle::record::{Finished, save};
use crate::battle::repository::{BattleRegistry, Message};
use crate::battle::types::{BattleReport, EndHook};
use crate::clock::Clock;
use crate::world::{
    WorldState, WorldStore, current_battle_place, finish_joint_battle, party_sharers,
};

/// 태스크가 끝날 때 월드에 확정하는 데 필요한 것들.
pub(in crate::battle) struct Context {
    /// 다시 보기 기록 저장소와 시드 로그용 시작 설정 (SRV-151).
    pub records: Arc<dyn BattleRecordStore>,
    pub setup: BattleSetup,
    pub world_id: String,
    pub store: WorldStore,
    pub clock: Arc<dyn Clock>,
    pub registry: BattleRegistry,
    /// 전투를 치르는 캐릭터들 (공동 전투면 여럿).
    pub members: Vec<u64>,
    pub on_end: Option<EndHook>,
}

/// 틱 루프를 띄운다 (tokio 런타임 안에서 부른다). 연결된 구독자가 없어도 상한 틱까지 돌아 끝난다.
pub(in crate::battle) fn spawn(
    state: BattleState,
    start: &BattleStartInfo,
    inbox: mpsc::Receiver<Message>,
    context: Context,
    absent: Vec<u64>,
) {
    let period = Duration::from_millis(u64::from(start.tick_ms));
    let mut session = Session::new(state);
    // 시작할 때 접속하지 않은 멤버는 처음부터 자동 조종이다.
    for member in absent {
        session.set_present(member, false);
    }
    tokio::spawn(run(session, inbox, period, context));
}

async fn run(
    mut session: Session,
    mut inbox: mpsc::Receiver<Message>,
    period: Duration,
    context: Context,
) {
    let mut ticker = tick_timer(period);
    let end = loop {
        tokio::select! {
            _ = ticker.tick() => match advance(&mut session, period) {
                Ok(Advance { frame, end }) => {
                    publish(&session, &context, &frame);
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

/// 처음 시각을 기준으로 한 절대 격자(`start + n·period`)에서 틱을 낸다.
/// `Delay` 는 늦게 깬 시각부터 다음 틱을 다시 재서 깰 때마다 1ms 안팎이 쌓인다(200ms → 약 202ms, server#379).
/// `Skip` 은 격자를 지키고, 한 틱 넘게 늦으면 몰아서 따라잡지 않고 건너뛴다: 틱 간격이 클라이언트 보간의 전제다.
fn tick_timer(period: Duration) -> Interval {
    let mut ticker = interval_at(Instant::now() + period, period);
    ticker.set_missed_tick_behavior(MissedTickBehavior::Skip);
    ticker
}

/// 틱 프레임을 멤버마다 그 사람의 행동 후보를 얹어 그 사람에게만 낸다 (D-188: 각자 자기 캐릭터만 조종한다).
fn publish(session: &Session, context: &Context, frame: &BattleFrame) {
    for &member in &context.members {
        let frame = session.frame_for(frame, member);
        context
            .store
            .publish_battle_to(member, BattleMessage::BattleFrame(frame));
    }
}

fn answer(session: &mut Session, message: Message) {
    // 받는 쪽이 끊겼어도 입력은 이미 쌓였거나 거절됐다.
    match message {
        Message::Input {
            actor,
            request,
            reply,
        } => {
            let _ = reply.send(session.submit(actor, &request));
        }
        Message::Presence { character, present } => session.set_present(character, present),
        Message::Snapshot { viewer, reply } => {
            let _ = reply.send(session.snapshot(viewer));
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
        party: None,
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
        members,
        mut on_end,
    } = context;
    registry.remove(&world_id, end.battle_id);
    let (state, replay, connected) = session.into_parts();
    let finished = Finished {
        world_id: world_id.clone(),
        ended_at_ms: i64::try_from(clock.now().server_time_ms).unwrap_or(i64::MAX),
        rule_version: state.rule_version(),
        setup,
        commands: state.command_log().to_vec(),
        replay,
        end: end.clone(),
        place: match members.first() {
            Some(&first) => current_battle_place(&store, first)
                .await
                .unwrap_or_default(),
            None => None,
        },
    };
    end.replay_available = save(records.as_ref(), finished).await;
    let report = BattleReport {
        end: end.clone(),
        state,
    };
    let mut reports = member_reports(&report, &members, &connected);
    if members.len() > 1 {
        // 경험치를 나눌 인원은 멤버의 부대(포획 몬스터)까지 세어야 해서 월드에서 센다.
        let ends = reports
            .iter()
            .map(|(member, report)| (*member, report.end.clone()))
            .collect();
        let sharers = party_sharers(&store, ends)
            .await
            .unwrap_or(members.len() as u32);
        for (_, report) in &mut reports {
            if let Some(party) = &mut report.end.party {
                party.sharers = sharers;
            }
        }
    }
    let ends = reports
        .iter()
        .map(|(member, report)| (*member, report.end.clone()))
        .collect();
    let apply = move |world: &mut WorldState, member: u64| {
        let Some(hook) = on_end.as_mut() else {
            return;
        };
        if let Some((_, report)) = reports.iter().find(|(id, _)| *id == member) {
            hook(world, report);
        }
    };
    if finish_joint_battle(&store, clock, ends, apply)
        .await
        .is_err()
    {
        tracing::error!(world = %world_id, "전투 종료를 월드에 확정하지 못했다");
    }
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
    use tokio::time::advance as pause_advance;

    #[tokio::test(start_paused = true)]
    async fn tick_timer_keeps_its_grid_when_a_wakeup_is_late() {
        let period = Duration::from_millis(200);
        let mut ticker = tick_timer(period);
        assert_eq!(ticker.missed_tick_behavior(), MissedTickBehavior::Skip);
        let start = Instant::now();
        // 첫 틱에 5ms 늦게 깬 뒤에도 다음 틱은 격자(400ms)에 맞는다 (`Delay` 라면 405ms).
        pause_advance(Duration::from_millis(205)).await;
        ticker.tick().await;
        ticker.tick().await;
        assert_eq!(start.elapsed(), Duration::from_millis(400));
    }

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
