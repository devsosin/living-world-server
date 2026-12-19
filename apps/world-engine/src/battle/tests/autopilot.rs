//! 접속이 끊긴 전투의 자동 조종 (D-017): 접속자가 없으면 자동 조종으로 시작하고,
//! 접속하면 직접 조종으로 돌아가며, 모두 끊기면 다시 자동 조종이 된다.

use living_world_rules::battle::{BattleCommand, LoggedCommand};

use super::fixture::tracked_rig;
use crate::battle::BattleReport;
use crate::world::DEV_WORLD_ID;

const OFF: BattleCommand = BattleCommand::Autopilot { on: false };
const ON: BattleCommand = BattleCommand::Autopilot { on: true };

fn toggles(log: &[LoggedCommand]) -> Vec<BattleCommand> {
    log.iter().map(|logged| logged.command).collect()
}

/// 끝난 전투에서 플레이어 유닛이 자동 조종 중인가.
fn player_on_autopilot(report: &BattleReport) -> bool {
    let player = report
        .state
        .units
        .iter()
        .find(|unit| unit.is_player_character);
    player.is_some_and(|unit| unit.autopilot)
}

#[tokio::test(start_paused = true)]
async fn a_battle_without_listeners_starts_on_autopilot() {
    let rig = tracked_rig();
    let captured = rig.start_capturing(1).await;
    rig.ticks(160).await;
    let report = captured.lock().unwrap().clone().expect("전투가 끝났다");
    assert_eq!(toggles(report.state.command_log()), vec![ON]);
    assert!(player_on_autopilot(&report));
}

#[tokio::test(start_paused = true)]
async fn connecting_returns_control_and_the_last_disconnect_hands_it_back() {
    let rig = tracked_rig();
    let battles = rig.app.battles().clone();
    let character = rig
        .app
        .world(DEV_WORLD_ID)
        .unwrap()
        .run(|state| state.roster.active())
        .await
        .unwrap();
    // 접속은 명부의 연결로 센다: 시작할 때 연결된 멤버는 직접 조종으로 시작한다.
    let link = rig
        .world(move |state| state.roster.connect(character))
        .await;
    battles.connected(DEV_WORLD_ID, character).await;
    let captured = rig.start_capturing(1).await;
    rig.ticks(10).await;
    battles.disconnected(DEV_WORLD_ID, character).await;
    rig.ticks(10).await;
    battles.connected(DEV_WORLD_ID, character).await;
    rig.ticks(160).await;
    let report = captured.lock().unwrap().clone().expect("전투가 끝났다");
    assert_eq!(toggles(report.state.command_log()), vec![ON, OFF]);
    assert!(!player_on_autopilot(&report));
    drop(link);
}
