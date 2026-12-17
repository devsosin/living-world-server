//! 막대 채우기와 +1 판정.

use living_world_domain::character::Character;
use living_world_domain::stats::StatId;

use super::source::{PROGRESS_SCALE, STAT_TRAINING_CAP, TrainingSource};

/// 수련으로 스탯이 +1 올랐다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Trained {
    pub stat: StatId,
    /// 이 스탯의 수련으로 얻은 포인트 합계 (올린 뒤).
    pub gained: u32,
}

/// 레벨별 수련 상한: `min(8, 1 + floor(레벨 ÷ 10))`. 초반 허수아비로 레벨 포인트를 건너뛰지 못하게 한다.
pub fn level_cap(level: u32) -> u32 {
    (1 + level / 10).min(STAT_TRAINING_CAP)
}

/// 이미 `gained` 개를 얻은 스탯의 다음 +1 에 필요한 막대 양: `T × (1 + gained ÷ 4)` (체감).
pub fn required(gained: u32) -> u64 {
    PROGRESS_SCALE * (4 + u64::from(gained)) / 4
}

/// `source` 활동 `amount` 번(걷기·달리기는 초)을 `day`(게임 날짜) 에 올린다. +1 이 나면 돌려준다.
/// 상한에 닿았거나 오늘 이미 +1 을 얻은 스탯은 막대를 올리지 않는다 (이월 없음).
/// 막대가 차면 +1 이 되고 남은 양은 버린다 (한 번에 여러 개가 오르지 않는다).
pub fn credit(
    character: &mut Character,
    day: u64,
    source: TrainingSource,
    amount: u64,
) -> Option<Trained> {
    let stat = source.stat();
    let gained = character.trained.get(stat);
    if gained >= level_cap(character.level) || amount == 0 {
        return None;
    }
    let slot = character.training.get_mut(stat);
    if slot.last_gain_day == Some(day) {
        return None;
    }
    slot.progress = slot
        .progress
        .saturating_add(source.unit().saturating_mul(amount));
    if slot.progress < required(gained) {
        return None;
    }
    slot.progress = 0;
    slot.last_gain_day = Some(day);
    character.trained = character.trained.with_added(stat, 1);
    Some(Trained {
        stat,
        gained: gained + 1,
    })
}
