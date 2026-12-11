//! 제국력 달력 값과 표기.

use std::fmt;

use serde::{Deserialize, Serialize};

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
