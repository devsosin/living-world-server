//! 게임 시각의 시간대: 지각 반경 배율과 장면 그림(design/30)이 같은 구분을 쓴다.

use serde::{Deserialize, Serialize};

use super::game_time::GameTime;

/// 게임 시각의 시간대.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DayPhase {
    /// 20~05시.
    Night,
    /// 05~06시.
    Dawn,
    /// 06~18시.
    Day,
    /// 18~20시.
    Dusk,
}

impl DayPhase {
    /// `time` 의 시간대.
    pub fn at(time: GameTime) -> DayPhase {
        match time.to_calendar().hour {
            6..=17 => DayPhase::Day,
            5 => DayPhase::Dawn,
            18 | 19 => DayPhase::Dusk,
            _ => DayPhase::Night,
        }
    }
}
