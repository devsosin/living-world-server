//! 월드 기능: 스냅샷 조회와 행동 요청. handler → usecase → repository 한 방향.

mod constants;
mod errors;
mod faction;
mod handler;
mod persist;
mod repository;
mod roster;
mod scheduler;
mod types;
mod usecase;
mod war;

use axum::Router;
use axum::routing::{delete, get, post};

use crate::app::AppState;

pub use constants::DEV_WORLD_ID;
pub use errors::WorldError;
pub use persist::{
    CatchUpPlan, EnrollError, Opened, PersistError, Persister, SavedClock, StartingKit, open, plan,
    starting_character,
};
pub use repository::{
    ClientSignal, EventLog, WorldStore, builtin_state, initial_state, playable_state,
    playable_state_from,
};
pub use roster::{
    AccessError, CHARACTER_HEADER, Caller, DEFAULT_MAX_PLAYERS, Lease, LegacySessions, Personal,
    Player, Roster, Seat, SessionResolver, SignupError, SignupPolicy, parse_character,
};
pub(crate) use scheduler::spawn_party_ticker;
pub use scheduler::{CommandSource, Scheduler, spawn as spawn_scheduler, start as start_scheduler};
pub use types::{AwayMark, WorldState};
pub use usecase::{
    CatalogDelivery, CatchUpReport, InterruptedReport, Start, Subscription, abort_engaging,
    away_marks, begin_battle, catch_up, current_battle_place, finish_battle, note_away,
    party_connect, party_disconnect, resolve_interrupted, subscribe, summarize_all, welcome_back,
};
pub(crate) use usecase::{
    apply_mute as apply_chat_mute, cancel_event as cancel_world_event, lift_mute as lift_chat_mute,
    pause as pause_world, resume as resume_world,
};
pub(crate) use usecase::{evaluate_approved as evaluate_approved_proposal, spawn_launcher};

/// 경로 표.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/codex", get(handler::codex_index))
        .route("/codex/{table}", get(handler::codex_table))
        .route("/worlds/{world_id}/snapshot", get(handler::snapshot))
        .route("/worlds/{world_id}/actions", post(handler::actions))
        .route("/worlds/{world_id}/events", get(handler::events))
        .route(
            "/worlds/{world_id}/path_preview",
            get(handler::path_preview),
        )
        .route(
            "/worlds/{world_id}/allocation_preview",
            get(handler::allocation_preview),
        )
        .route(
            "/worlds/{world_id}/chat",
            get(handler::chat_history).post(handler::chat_send),
        )
        .route(
            "/worlds/{world_id}/blocks",
            get(handler::blocks).post(handler::block),
        )
        .route(
            "/worlds/{world_id}/blocks/{character_id}",
            delete(handler::unblock),
        )
        .route("/worlds/{world_id}/reports", post(handler::report))
}
