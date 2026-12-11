//! 게임 시각과 위치 타입. 월드 시계 자체는 별도 이슈(server#14)다.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::constants::{
    DAYS_PER_YEAR, EPOCH_YEAR, HOURS_PER_DAY, MINUTES_PER_HOUR, SECONDS_PER_MINUTE,
};
use crate::ids::{LocationId, RouteId};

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

/// 제국력 달력 값. `day` 는 해 안의 날짜(1~360).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalendarTime {
    pub year: u64,
    pub day: u64,
    pub hour: u64,
    pub minute: u64,
    pub second: u64,
}

impl fmt::Display for CalendarTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "제국력 {}년 {}일차 {:02}시 {:02}분 {:02}초",
            self.year, self.day, self.hour, self.minute, self.second
        )
    }
}

/// 캐릭터·부대의 위치: 노드 위, 또는 경로(간선) 위의 진행 지점.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Position {
    /// 장소에 머무는 중.
    AtNode { location: LocationId },
    /// `from` 에서 `to` 로 이동 중. 진행률은 `departed_at` 과 현재 시각으로 계산한다.
    OnRoute {
        route: RouteId,
        from: LocationId,
        to: LocationId,
        departed_at: GameTime,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    fn calendar(year: u64, day: u64, hour: u64, minute: u64, second: u64) -> CalendarTime {
        CalendarTime {
            year,
            day,
            hour,
            minute,
            second,
        }
    }

    #[test]
    fn zero_is_first_moment_of_epoch_year() {
        assert_eq!(GameTime(0).to_calendar(), calendar(1, 1, 0, 0, 0));
    }

    #[test]
    fn calendar_conversion_roundtrips_and_carries_over() {
        let time = GameTime::from_calendar(calendar(3, 12, 8, 40, 5)).unwrap();
        assert_eq!(time.to_calendar(), calendar(3, 12, 8, 40, 5));
        // 연말 마지막 초 + 1초 = 다음 해 1일 0시.
        let last = GameTime::from_calendar(calendar(3, 360, 23, 59, 59)).unwrap();
        assert_eq!(GameTime(last.0 + 1).to_calendar(), calendar(4, 1, 0, 0, 0));
    }

    #[test]
    fn from_calendar_rejects_out_of_range_values() {
        assert_eq!(GameTime::from_calendar(calendar(0, 1, 0, 0, 0)), None);
        assert_eq!(GameTime::from_calendar(calendar(1, 0, 0, 0, 0)), None);
        assert_eq!(GameTime::from_calendar(calendar(1, 361, 0, 0, 0)), None);
        assert_eq!(GameTime::from_calendar(calendar(1, 1, 24, 0, 0)), None);
        assert_eq!(GameTime::from_calendar(calendar(1, 1, 0, 60, 0)), None);
        assert_eq!(GameTime::from_calendar(calendar(1, 1, 0, 0, 60)), None);
    }

    #[test]
    fn display_uses_imperial_calendar_format() {
        let text = calendar(3, 12, 8, 40, 5).to_string();
        assert_eq!(text, "제국력 3년 12일차 08시 40분 05초");
    }

    #[test]
    fn position_serializes_with_type_tag() {
        let at_node = Position::AtNode {
            location: LocationId::new("gate"),
        };
        let json = serde_json::to_string(&at_node).unwrap();
        assert_eq!(json, r#"{"type":"at_node","location":"gate"}"#);
        assert_eq!(serde_json::from_str::<Position>(&json).unwrap(), at_node);
    }
}
