//! 국경전 (SRV-41): 사건이 국경전에 들어가면 양측 병력을 편성(`start`)하고, 스케줄러가 `WAR_PHASE_HOURS` 마다
//! `rules::war::step` 을 한 단계씩 풀어(`stage`) `war_report` 를 확정하며, 끝나면 영토·세력에 반영한다(`settle`).
//! 규칙은 `rules::war` 가 정하고 여기는 확정(상태 변경·이벤트)만 한다. 단계 난수는 월드 시드·사건·단계에서 파생해
//! 따라잡기로 처리해도 실시간과 같다. 수치는 모두 가설이다 (`constants`).

mod constants;
mod report;
mod settle;
mod stage;
mod start;
mod state;
mod text;

pub(in crate::world) use settle::Shift;
pub(in crate::world) use stage::{finish, run};
pub(in crate::world) use start::start;
pub use state::ActiveWar;

#[cfg(test)]
pub(in crate::world) mod tests;
