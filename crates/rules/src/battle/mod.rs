//! 실시간 틱 전투 시뮬레이션 코어 (헤드리스). 서버 권위·결정적: 시드와 `(틱, 명령)` 로그가 같으면
//! 결과가 같다. 전투 시간은 월드 시계에 반영하지 않으며 틱 번호로만 센다.
//! 입력 처리는 server#16, 테이밍은 server#8, 실행(엔진·워커)은 server#18 이 이 코어를 호출한다.

mod ai;
mod attack;
mod config;
pub mod constants;
mod errors;
mod events;
mod geometry;
mod outcome;
mod replay;
mod state;
mod step;
mod types;

pub use attack::{damage, hit_chance};
pub use config::BattleConfig;
pub use errors::BattleError;
pub use events::{BattleEvent, TickResult, UnitFrame};
pub use geometry::Vec2;
pub use outcome::{
    BattleOutcome, BattleReward, DefeatPenalty, RewardLedger, experience_after_defeat,
};
pub use replay::replay;
pub use state::{BattleState, Combatant, start_battle};
pub use step::step;
pub use types::{BattleCommand, BattleId, BattleParticipant, BattleSetup, Bounty, Side, Tick};

#[cfg(test)]
mod tests;
