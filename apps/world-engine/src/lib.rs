//! world-engine: 메모리 월드 하나를 단일 writer(액터)로 들고 HTTP 로 스냅샷·행동을 처리한다.
//! 로직은 모두 이 lib 에 두고 `main.rs` 는 얇게 유지한다.

mod admin;
mod ai;
pub mod app;
pub mod auth;
pub mod battle;
mod boot;
mod catalog_bundle;
pub mod clock;
pub mod config;
mod errors;
mod health;
mod profile;
pub mod world;
mod ws;

pub use app::{AppState, router, run};
pub use boot::{build, load_catalog_world, persisted, persisted_using, persisted_with};
pub use world::{CommandSource, Scheduler};
