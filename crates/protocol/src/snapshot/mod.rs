//! 스냅샷: `GET /worlds/{world_id}/snapshot` 과 재접속 대체 메시지.

mod clock;
mod encounter;
mod movement;
mod view;

pub use clock::WorldClock;
pub use encounter::Encounter;
pub use movement::Movement;
pub use view::Snapshot;

#[cfg(test)]
mod tests;
