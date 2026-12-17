//! 스냅샷용 수련 진행: 스탯별 막대·상한·오늘 남은 횟수.

use living_world_domain::character::Character;
use living_world_domain::stats::{STAT_IDS, StatId};

use super::credit::{level_cap, required};

/// 스탯 하나의 수련 진행. `progress`·`next_at` 은 같은 단위라 비율로만 쓴다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrainingRow {
    pub stat: StatId,
    pub progress: u64,
    pub next_at: u64,
    /// 수련으로 얻은 포인트.
    pub gained: u32,
    /// 지금 레벨의 수련 상한.
    pub cap: u32,
    /// 오늘 더 얻을 수 있는 포인트 (0 또는 1). 상한에 닿았거나 오늘 이미 얻었으면 0.
    pub daily_left: u32,
}

/// 4 스탯의 수련 진행 (`day` 는 지금의 게임 날짜).
pub fn training_rows(character: &Character, day: u64) -> Vec<TrainingRow> {
    let cap = level_cap(character.level);
    STAT_IDS
        .into_iter()
        .map(|stat| {
            let gained = character.trained.get(stat);
            let slot = character.training.get(stat);
            let open = gained < cap && slot.last_gain_day != Some(day);
            TrainingRow {
                stat,
                progress: slot.progress,
                next_at: required(gained),
                gained,
                cap,
                daily_left: u32::from(open),
            }
        })
        .collect()
}
