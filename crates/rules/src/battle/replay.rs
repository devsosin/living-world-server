//! 재생: 같은 시작 입력과 명령 로그로 전투를 끝까지 다시 돌린다.

use super::errors::BattleError;
use super::events::TickResult;
use super::input::BattleCommand;
use super::logged::LoggedCommand;
use super::state::{BattleState, start_battle};
use super::step::step_logged;
use super::types::{BattleSetup, Tick};

/// 플레이어가 하나인 전투를 `(틱, 명령)` 로그로 끝까지 진행한다 (`replay_logged` 의 짧은 꼴).
pub fn replay(
    setup: BattleSetup,
    log: &[(Tick, BattleCommand)],
) -> Result<(BattleState, Vec<TickResult>), BattleError> {
    let log: Vec<LoggedCommand> = log.iter().copied().map(LoggedCommand::from).collect();
    replay_logged(setup, &log)
}

/// 끝까지 진행해 최종 상태와 모든 틱 결과를 돌려준다. 틱 상한이 있어 반드시 끝난다.
pub fn replay_logged(
    setup: BattleSetup,
    log: &[LoggedCommand],
) -> Result<(BattleState, Vec<TickResult>), BattleError> {
    let mut state = start_battle(setup)?;
    let mut ticks = Vec::new();
    while !state.is_finished() {
        ticks.push(step_logged(&mut state, log)?);
    }
    Ok((state, ticks))
}
