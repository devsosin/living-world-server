//! 월드 use case: 규칙(`rules`)을 불러 검증하고, 액터 안에서 상태 변경·이벤트 기록·응답 조립을 한다.

mod act;
mod army;
mod bag;
mod battle;
mod catch_up;
mod change;
mod contact;
mod contribute;
mod effective;
pub(in crate::world) mod emit;
mod encounter;
mod engage;
mod growth;
mod interrupted;
pub(in crate::world) mod josa;
mod loot;
mod mode;
mod moves;
mod narration;
mod nearby;
mod outcome;
mod preview;
mod recent;
mod recovery;
mod rest;
mod resume;
pub(in crate::world) mod settle;
mod shop;
mod skill_text;
mod skills;
mod snapshot;
mod stamina;
mod subscribe;
mod summary;
mod text;
mod travel_log;
mod travel_text;
mod travel_triggers;
mod trip_stats;
mod view;

pub(super) use act::{act, malformed};
pub use battle::{abort_engaging, begin_battle, finish_battle};
pub use catch_up::{CatchUpReport, catch_up};
pub(crate) use engage::spawn_launcher;
pub use interrupted::{InterruptedReport, resolve_interrupted};
pub(in crate::world) use nearby::character_point;
pub(super) use preview::path_preview;
pub(super) use recent::recent_events;
pub(super) use settle::settle;
pub(super) use snapshot::snapshot;
pub use subscribe::{Start, Subscription, subscribe};
pub use summary::{mark as away_mark, note_away, summarize, welcome_back};

#[cfg(test)]
mod tests;
