//! 세력·영토·사건: 세력 틱(경제·Chief 결정), 사건 생애, 스냅샷 `world`. 규칙은 `rules::chief`·`rules::events` 가 정하고
//! 여기는 검증을 거쳐 확정하고 이벤트를 남긴다 (AI 는 제안만, 확정은 엔진이 한다).

mod constants;
mod danger;
mod decision;
mod economy;
mod effects;
pub(in crate::world) mod lifecycle;
mod news;
mod participation;
mod state;
mod text;
mod tick;
mod view;

pub(in crate::world) use danger::danger_bonuses;
pub(in crate::world) use decision::inputs as chief_inputs;
pub(in crate::world) use lifecycle::{cancel as cancel_event, close_by_war};
pub(in crate::world) use participation::{ContributeError, any_open, contribute_event, hunt};
pub use state::Politics;
pub use tick::TICK_SECONDS;
pub(in crate::world) use tick::run as tick;
pub use view::world_view;

#[cfg(test)]
mod tests;
