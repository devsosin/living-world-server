//! 틱 안 행동 순서 (D-166 D, #472): 민첩(주도권) 순, 동률은 전투 시드로 틱마다 결정적으로 깬다.

use std::cmp::Reverse;

use super::state::BattleState;

/// 이번 틱의 유닛 행동 순서(인덱스). 이동 속도(민첩에서 나온 값)가 큰 유닛이 먼저이고,
/// 같으면 `(시드, 틱, 유닛 id)` 해시가 작은 쪽이 먼저다. 난수 흐름은 건드리지 않으므로 같은 시드·틱이면 늘 같은 순서다.
pub(super) fn order(state: &BattleState) -> Vec<usize> {
    let mut order: Vec<usize> = (0..state.units.len()).collect();
    order.sort_by_key(|&index| {
        let unit = &state.units[index];
        (
            Reverse(unit.speed_percent),
            tie_break(state.seed(), state.tick, unit.id.0),
            index,
        )
    });
    order
}

/// 시드·틱·유닛으로 만든 동률 해시 (splitmix64 한 번씩 섞는다).
fn tie_break(seed: u64, tick: u32, unit: u64) -> u64 {
    let mixed = mix(seed ^ mix(u64::from(tick).wrapping_add(0x9E37_79B9_7F4A_7C15)));
    mix(mixed ^ unit)
}

fn mix(value: u64) -> u64 {
    let mut z = value.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}
