//! 직업.

use serde::{Deserialize, Serialize};

use super::constants::{ADVENTURER_BASE_STATS, ADVENTURER_GROWTH_PER_LEVEL};
use crate::stats::Stats;

/// 직업. PHASE 0 은 기본 직업 1종만 쓴다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Job {
    Adventurer,
}

impl Job {
    /// 레벨에 해당하는 능력치 (기본값 + 레벨당 증가량).
    pub fn stats_at(self, level: u32) -> Stats {
        match self {
            Job::Adventurer => {
                ADVENTURER_BASE_STATS.grown(ADVENTURER_GROWTH_PER_LEVEL, level.saturating_sub(1))
            }
        }
    }
}
