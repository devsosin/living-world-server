//! 접속이 끊긴 전투의 자동 조종 (D-017): 접속자가 없으면 자동 조종으로 시작하고,
//! 접속하면 직접 조종으로 돌아가며, 모두 끊기면 다시 자동 조종이 된다.

use living_world_rules::battle::BattleCommand;

use super::fixture::tracked_rig;
use crate::world::DEV_WORLD_ID;

const OFF: BattleCommand = BattleCommand::Autopilot { on: false };
const ON: BattleCommand = BattleCommand::Autopilot { on: true };

fn toggles(log: &[(u32, BattleCommand)]) -> Vec<BattleCommand> {
    log.iter().map(|(_, command)| *command).collect()
}

#[tokio::test(start_paused = true)]
async fn a_battle_without_listeners_starts_on_autopilot() {
    let rig = tracked_rig();
    let captured = rig.start_capturing(1).await;
    rig.ticks(160).await;
    let report = captured.lock().unwrap().clone().expect("전투가 끝났다");
    assert_eq!(toggles(report.state.command_log()), vec![ON]);
    assert!(report.state.autopilot);
}

#[tokio::test(start_paused = true)]
async fn connecting_returns_control_and_the_last_disconnect_hands_it_back() {
    let rig = tracked_rig();
    let battles = rig.app.battles().clone();
    battles.connected(DEV_WORLD_ID).await;
    let captured = rig.start_capturing(1).await;
    rig.ticks(10).await;
    battles.disconnected(DEV_WORLD_ID).await;
    rig.ticks(10).await;
    battles.connected(DEV_WORLD_ID).await;
    rig.ticks(160).await;
    let report = captured.lock().unwrap().clone().expect("전투가 끝났다");
    assert_eq!(toggles(report.state.command_log()), vec![ON, OFF]);
    assert!(!report.state.autopilot);
}
