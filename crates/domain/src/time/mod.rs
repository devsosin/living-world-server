//! 게임 시각과 위치 타입. 월드 시계 자체는 별도 이슈(server#14)다.

mod calendar;
mod constants;
mod day_phase;
mod game_time;
mod position;

pub use calendar::CalendarTime;
pub use constants::{HOURS_PER_DAY, MINUTES_PER_HOUR, SECONDS_PER_MINUTE};
pub use day_phase::DayPhase;
pub use game_time::GameTime;
pub use position::Position;

#[cfg(test)]
mod tests;
