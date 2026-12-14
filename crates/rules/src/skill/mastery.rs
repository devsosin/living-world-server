//! 숙련 진행과 모호한 `fill` (D-037).

use living_world_domain::character::{Character, MASTERY_THRESHOLDS, level_for_counter};
use living_world_domain::ids::SkillId;

/// 다음 단계까지의 채움 비율을 4칸(0·0.25·0.5·0.75)으로 내림한 값. 최고 단계는 `None`.
/// 프로토콜이 이 값을 `MasteryFill` 로 옮긴다.
pub fn mastery_fill(counter: u32) -> Option<f64> {
    let level = level_for_counter(counter) as usize;
    let upper = *MASTERY_THRESHOLDS.get(level - 1)?;
    let lower = if level == 1 {
        0
    } else {
        MASTERY_THRESHOLDS[level - 2]
    };
    let steps = (counter - lower) * 4 / (upper - lower);
    Some(f64::from(steps.min(3)) / 4.0)
}

/// 발견한 스킬을 쓴 횟수를 `times` 만큼 올리고, 단계가 올랐으면 새 단계를 돌려준다.
/// 미발견 스킬은 아무 일도 하지 않는다 (사용 자체가 불가능하다).
pub fn train_skill(character: &mut Character, skill: &SkillId, times: u32) -> Option<u32> {
    let progress = character
        .skill_progress
        .iter_mut()
        .find(|progress| &progress.skill == skill)?;
    let before = progress.mastery();
    progress.counter = progress.counter.saturating_add(times);
    let after = progress.mastery();
    (after > before).then_some(after)
}
