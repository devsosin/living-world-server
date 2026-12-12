//! 전투 런타임: 전투 하나를 서버 고정 틱으로 돌리고(틱 루프 태스크) 프레임을 WebSocket 으로 낸다.
//! 입력(`POST /actions` + `battle_id`)은 검증 뒤 다음 틱에 적용한다. 시작·끝만 월드 이벤트와 시계를 건드린다.
//! handler → usecase → repository(전투 레지스트리) 한 방향이고, 틱 판정은 모두 `rules` 가 한다.

mod constants;
mod handler;
mod repository;
mod session;
mod types;
mod usecase;

pub(crate) use handler::submit_input;
pub use repository::BattleRegistry;
pub use types::{BattleReport, EndHook, StartBattle};
pub(crate) use usecase::{snapshot, start};

#[cfg(test)]
mod tests;
