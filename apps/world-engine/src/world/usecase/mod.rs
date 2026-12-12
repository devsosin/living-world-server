//! 월드 use case: 규칙(`rules`)을 불러 검증하고, 액터 안에서 상태 변경·이벤트 기록·응답 조립을 한다.

mod act;
mod battle;
mod change;
mod encounter;
mod moves;
mod preview;
mod settle;
mod snapshot;
mod subscribe;
mod text;
mod view;

pub(super) use act::{act, malformed};
pub use battle::{begin_battle, finish_battle};
pub(super) use preview::path_preview;
pub(super) use settle::settle;
pub(super) use snapshot::snapshot;
pub use subscribe::{Start, Subscription, subscribe};

#[cfg(test)]
mod tests;
