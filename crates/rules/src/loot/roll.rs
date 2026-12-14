//! 드롭 굴림: 같은 시드·전투 ID·개체 ID 면 같은 결과.

use living_world_domain::EntityId;
use living_world_domain::ids::ItemId;
use living_world_domain::item::DropTable;

use crate::random::{RandomSource, SeededRandom};

const MIX_WORLD: u64 = 0x9E37_79B9_7F4A_7C15;
const MIX_BATTLE: u64 = 0xBF58_476D_1CE4_E5B9;
const MIX_UNIT: u64 = 0x94D0_49BB_1331_11EB;

/// 한 적(`unit`)이 낸 드롭을 굴린다. 같은 아이템이 여러 번 나오면 그 수만큼 ID 가 반복된다
/// (`Bounty::drops` 와 같은 모양, 묶음 합산은 정산이 한다).
pub fn roll_drops(table: &DropTable, world_seed: u64, battle: u64, unit: EntityId) -> Vec<ItemId> {
    let mut random = SeededRandom::new(derive_seed(world_seed, battle, unit));
    let total: u64 = u64::from(table.nothing)
        + table
            .entries
            .iter()
            .map(|entry| u64::from(entry.weight))
            .sum::<u64>();
    let mut drops = Vec::new();
    if total == 0 {
        return drops;
    }
    for _ in 0..table.rolls {
        let mut point = (random.next_unit() * total as f64) as u64;
        // 수량은 선택과 무관하게 항상 한 번 더 뽑아 수열이 선택 결과에 흔들리지 않게 한다.
        let amount_unit = random.next_unit();
        for entry in &table.entries {
            let weight = u64::from(entry.weight);
            if point < weight {
                let span = u64::from(entry.max.saturating_sub(entry.min)) + 1;
                let count = entry.min + (amount_unit * span as f64) as u32;
                drops.extend((0..count).map(|_| entry.item.clone()));
                break;
            }
            point -= weight;
        }
    }
    drops
}

fn derive_seed(world_seed: u64, battle: u64, unit: EntityId) -> u64 {
    world_seed.wrapping_mul(MIX_WORLD)
        ^ battle.wrapping_add(1).wrapping_mul(MIX_BATTLE)
        ^ unit.0.wrapping_add(1).wrapping_mul(MIX_UNIT)
}
