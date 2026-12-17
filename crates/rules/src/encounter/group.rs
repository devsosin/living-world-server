//! 마릿수 결정: 종 기본 무리 크기(평소의 변화)와 플레이어 쪽 전력 비례(부대가 커지면 늘어남).

use living_world_domain::attributes::Attributes;
use living_world_domain::monster::PackRange;
use living_world_domain::roamer::RoamerSize;

use super::constants::{
    ABSOLUTE_GROUP_CAP, AFFORD_PERCENT, BASE_RATIO_PERCENT, DANGER_RATIO_PERCENT,
    MAX_RATIO_PERCENT, SIDE_RATIO_STEP, SOLO_RATIO_PERCENT,
};
use super::depth::DepthTier;

/// 무리 구성 입력.
#[derive(Debug, Clone, Copy)]
pub struct GroupInput<'a> {
    /// 적 한 마리의 능력치.
    pub foe: Attributes,
    /// 종의 무리 크기. 없으면 한 마리.
    pub pack: Option<PackRange>,
    /// 플레이어 쪽 출전자 능력치 (플레이어 포함, 장비 반영).
    pub allies: &'a [Attributes],
    /// 조우 지점의 실효 위험도 (1~5 로 자른다).
    pub danger: u8,
    /// 조우 지점의 깊이 (D-054).
    pub depth: DepthTier,
    pub pick: PackPick,
}

/// 기본 무리 크기를 어떻게 고르는가.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PackPick {
    /// 기습: 0~1 난수로 범위 안에서 고른다.
    Roll(f64),
    /// 배회 개체: 개체 규모가 정한다 (한 마리 → 최소, 소수 → 가운데, 다수 → 최대).
    Size(RoamerSize),
}

/// 전력 점수: 최대 HP × 공격력. 어느 쪽이 얼마나 버티고 때리는가의 거친 척도다.
pub fn power(stats: Attributes) -> u64 {
    u64::from(stats.max_hp) * u64::from(stats.attack)
}

/// 적 마릿수. 늘 1 이상, 종 상한(`pack.cap`)과 절대 상한 이하다.
/// `max(전력 비례 수, min(기본 무리 크기, 감당 가능한 수))` — 혼자인 약한 플레이어는 한 마리만 만나고,
/// 부대가 커질수록 위험도에 따른 비율만큼 늘어난다.
pub fn group_size(input: &GroupInput<'_>) -> u32 {
    let pack = input.pack.unwrap_or(PackRange {
        min: 1,
        max: 1,
        cap: 1,
    });
    let cap = u64::from(pack.cap.max(pack.max).clamp(1, ABSOLUTE_GROUP_CAP));
    let side: u64 = input.allies.iter().map(|stats| power(*stats)).sum();
    let foe = power(input.foe).max(1);
    let danger = u64::from(input.danger.clamp(1, 5));
    // 비율 = 기본 + 위험도 + 깊이, 상한 70%. 출전자가 적을수록 더 낮게 묶어 혼자인 플레이어를 지킨다.
    let members = input.allies.len().max(1) as u64;
    let side_cap = SOLO_RATIO_PERCENT + SIDE_RATIO_STEP * (members - 1);
    let ratio =
        (BASE_RATIO_PERCENT + DANGER_RATIO_PERCENT * (danger - 1) + input.depth.ratio_bonus())
            .min(MAX_RATIO_PERCENT)
            .min(side_cap);
    let proportional = side * ratio / (foe * 100);
    let affordable = (side * 100 / (foe * AFFORD_PERCENT)).max(1);
    let flavor = u64::from(base_size(pack, input.pick)).min(affordable);
    proportional.max(flavor).clamp(1, cap) as u32
}

/// 종 범위 안의 기본 마릿수.
fn base_size(pack: PackRange, pick: PackPick) -> u32 {
    let (min, max) = (pack.min.max(1), pack.max.max(pack.min).max(1));
    match pick {
        PackPick::Roll(roll) => {
            let span = f64::from(max - min + 1);
            (min + (roll.clamp(0.0, 0.999_999) * span) as u32).min(max)
        }
        PackPick::Size(RoamerSize::One) => min,
        PackPick::Size(RoamerSize::Few) => (min + max).div_ceil(2),
        PackPick::Size(RoamerSize::Many) => max,
    }
}
