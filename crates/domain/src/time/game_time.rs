//! 게임 시각: 게임 초 단위 값과 제국력 변환.

use serde::{Deserialize, Serialize};

use super::calendar::CalendarTime;
use super::constants::{
    DAYS_PER_YEAR, EPOCH_YEAR, HOURS_PER_DAY, MINUTES_PER_HOUR, SECONDS_PER_MINUTE,
};

/// 게임 시각: 서버 단일 시계의 게임 초 단위 값. `0` = 제국력 1년 1일 00:00:00.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct GameTime(pub u64);

impl GameTime {
    /// 달력 값에서 게임 시각을 만든다. `day` 는 1 부터 시작한다 (범위 밖이면 `None`).
    pub fn from_calendar(calendar: CalendarTime) -> Option<GameTime> {
        let valid = calendar.year >= EPOCH_YEAR
            && (1..=DAYS_PER_YEAR).contains(&calendar.day)
            && calendar.hour < HOURS_PER_DAY
            && calendar.minute < MINUTES_PER_HOUR
            && calendar.second < SECONDS_PER_MINUTE;
        if !valid {
            return None;
        }
        let days = (calendar.year - EPOCH_YEAR) * DAYS_PER_YEAR + (calendar.day - 1);
        let hours = days * HOURS_PER_DAY + calendar.hour;
        let minutes = hours * MINUTES_PER_HOUR + calendar.minute;
        Some(GameTime(minutes * SECONDS_PER_MINUTE + calendar.second))
    }

    /// 제국력 달력 값으로 변환한다.
    pub fn to_calendar(self) -> CalendarTime {
        let total_minutes = self.0 / SECONDS_PER_MINUTE;
        let total_hours = total_minutes / MINUTES_PER_HOUR;
        let total_days = total_hours / HOURS_PER_DAY;
        CalendarTime {
            year: EPOCH_YEAR + total_days / DAYS_PER_YEAR,
            day: total_days % DAYS_PER_YEAR + 1,
            hour: total_hours % HOURS_PER_DAY,
            minute: total_minutes % MINUTES_PER_HOUR,
            second: self.0 % SECONDS_PER_MINUTE,
        }
    }

    /// 게임 분 단위로 더한 시각.
    pub fn plus_minutes(self, minutes: u64) -> GameTime {
        GameTime(self.0 + minutes * SECONDS_PER_MINUTE)
    }

    /// `earlier` 이후 흐른 게임 초 (거꾸로면 0).
    pub fn seconds_since(self, earlier: GameTime) -> u64 {
        self.0.saturating_sub(earlier.0)
    }
}
