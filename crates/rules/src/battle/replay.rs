//! 재생: 같은 시작 입력과 `(틱, 명령)` 로그로 전투를 끝까지 다시 돌린다.

use super::errors::BattleError;
use super::events::TickResult;
use super::input::BattleCommand;
use super::state::{BattleState, start_battle};
use super::step::step;
use super::types::{BattleSetup, Tick};

/// 끝까지 진행해 최종 상태와 모든 틱 결과를 돌려준다. 틱 상한이 있어 반드시 끝난다.
pub fn replay(
    setup: BattleSetup,
    log: &[(Tick, BattleCommand)],
) -> Result<(BattleState, Vec<TickResult>), BattleError> {
    let mut state = start_battle(setup)?;
    let mut ticks = Vec::new();
    while !state.is_finished() {
        ticks.push(step(&mut state, log)?);
    }
    Ok((state, ticks))
}
