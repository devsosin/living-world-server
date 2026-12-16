//! 세계 사건 규칙 (design/09, SRV-37): 상태기계, 기여 → 진행 판정, 연쇄(후속 사건), 시작 조건(밀도 상한·시작 지역 보호).
//! 순수 함수다: 시각과 난수는 인자로 받아 같은 입력이면 같은 결과다. 수치는 가설이다 (open-questions 85번).

mod budget;
mod chain;
mod constants;
mod errors;
mod progress;
mod spawn;
mod transition;

pub use budget::{ai_event_budget_left, prune_ai_event_log};
pub use chain::{Followup, followup};
pub use constants::*;
pub use errors::EventError;
pub use progress::contribute;
pub use spawn::{EventPlan, SpawnContext, SpawnDenied, can_start, plan};
pub use transition::{Closing, activate, cancel, close_by_war, open, settle};

#[cfg(test)]
mod tests;
