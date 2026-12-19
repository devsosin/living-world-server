//! 월드 use case: 규칙(`rules`)을 불러 검증하고, 액터 안에서 상태 변경·이벤트 기록·응답 조립을 한다.

mod act;
mod activity;
mod affinity;
mod allocation_preview;
mod army;
mod auto_train;
mod bag;
mod battle;
mod bond;
mod catch_up;
mod change;
mod chat;
mod codex;
mod codex_view;
mod contact;
mod contribute;
mod control;
mod convoy;
mod dialogue;
mod discover;
mod dummy;
mod dungeon;
mod effective;
pub(in crate::world) mod emit;
mod encounter;
mod encounter_lock;
mod engage;
mod explore;
mod feed;
mod formation;
mod growth;
mod interrupted;
mod investigate;
pub(in crate::world) mod josa;
mod leadership;
mod loot;
mod mode;
mod moves;
mod narration;
mod nearby;
mod npc;
mod offers;
mod outcome;
mod party;
mod place;
mod preview;
pub(in crate::world) mod proposal;
mod quest;
mod recent;
mod recovery;
mod rest;
mod resume;
mod scene;
pub(in crate::world) mod settle;
mod shop;
mod skill_text;
mod skills;
mod snapshot;
mod special;
mod stage;
mod staging;
mod stamina;
mod stats;
mod subscribe;
mod summary;
mod tavern;
mod text;
mod trail_text;
mod travel_log;
mod travel_text;
mod travel_triggers;
mod trip_stats;
mod unit_combat;
mod unit_jobs;
mod unit_skill_order;
mod unit_stats;
mod upkeep;
mod view;

pub(super) use act::{act, malformed};
pub(super) use allocation_preview::allocation_preview;
pub use battle::{abort_engaging, begin_battle, current_battle_place, finish_battle};
pub use catch_up::{CatchUpReport, catch_up};
pub(crate) use chat::{apply_mute, lift_mute};
pub(in crate::world) use chat::{
    blocked_list, blocker, history as chat_history, report_of, send as chat_send,
};
pub(super) use codex::{backfill as backfill_codex, observe as observe_codex};
pub(super) use codex_view::{index as codex_index, table as codex_table};
pub(crate) use control::{cancel_event, pause, resume};
pub(crate) use engage::spawn_launcher;
pub use interrupted::{InterruptedReport, resolve_interrupted};
pub(in crate::world) use nearby::character_point;
pub(in crate::world) use offers::{
    reconcile as reconcile_offers, reevaluates as reevaluates_offers,
};
pub use party::{
    TICK_SECONDS as PARTY_TICK_SECONDS, connect as party_connect, disconnect as party_disconnect,
    restored as party_restored, tick as party_tick,
};
pub(super) use preview::path_preview;
pub(in crate::world) use proposal::evaluate as evaluate_proposal;
pub(crate) use proposal::evaluate_approved;
pub(in crate::world) use quest::{
    apply as apply_quest_offer, observe as observe_quests, trigger as quest_trigger,
};
pub(super) use recent::recent_events;
pub(super) use settle::settle;
pub use snapshot::CatalogDelivery;
pub(super) use snapshot::snapshot;
pub(in crate::world) use staging::apply as apply_staging;
pub use subscribe::{Start, Subscription, subscribe};
pub use summary::{mark_all as away_marks, note_away, summarize_all, welcome_back};
pub(super) use upkeep::next_midnight;

#[cfg(test)]
mod tests;
