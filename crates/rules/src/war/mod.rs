//! 분대 집계 국경전 (D-004, design/05 "PHASE 1 분대 전투 모델"): 수백 병력의 전투를 단계(라운드)제 집계 판정으로 푼다.
//! 순수 함수다: 엔진·시계·I/O 의존이 없고 난수는 인자로 받아 같은 상태·명령·시드면 같은 단계 결과다.
//! 수치는 모두 가설이다 (`constants`, open-questions).

mod casualties;
mod constants;
mod power;
mod report;
mod setup;
mod step;
mod types;

pub use constants::*;
pub use report::{SideReport, SquadReport, WarReport, WarStatus};
pub use setup::{boost_percent, muster, phase_seed};
pub use step::{conclude, step};
pub use types::{SideOrders, Squad, Stance, UnitClass, WarOrders, WarOutcome, WarSide, WarState};

#[cfg(test)]
mod tests;
