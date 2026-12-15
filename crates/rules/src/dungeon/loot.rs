//! 보물·함정 방 굴림.

use living_world_domain::ids::{ItemId, RoomId};
use living_world_domain::world::DungeonLoot;

use super::rng::room_roll;

/// 방의 보상을 굴린다: `rolls` 번 꽝 가중치 포함 가중치대로 고르고 수량은 범위 안에서 정한다. 같은 입력이면 같은 결과다.
pub fn roll_loot(
    loot: &DungeonLoot,
    world_seed: u64,
    run_id: u64,
    room: &RoomId,
) -> Vec<(ItemId, u32)> {
    let total: u32 = loot.nothing + loot.entries.iter().map(|e| e.weight).sum::<u32>();
    let mut drops: Vec<(ItemId, u32)> = Vec::new();
    for roll in 0..u64::from(loot.rolls) {
        let mut pick = room_roll(world_seed, run_id, room, roll * 2 + 1) * f64::from(total);
        if pick < f64::from(loot.nothing) {
            continue;
        }
        pick -= f64::from(loot.nothing);
        let Some(entry) = loot.entries.iter().find(|entry| {
            pick -= f64::from(entry.weight);
            pick < 0.0
        }) else {
            continue;
        };
        let span = entry.max - entry.min + 1;
        let count = entry.min
            + (room_roll(world_seed, run_id, room, roll * 2 + 2) * f64::from(span)) as u32;
        match drops.iter_mut().find(|(item, _)| item == &entry.item) {
            Some((_, have)) => *have += count.min(entry.max),
            None => drops.push((entry.item.clone(), count.min(entry.max))),
        }
    }
    drops
}
