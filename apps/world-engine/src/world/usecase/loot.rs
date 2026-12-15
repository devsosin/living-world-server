//! 전리품 정산: 가방에 들어가는 만큼 넣고 나머지는 보류, 보류가 넘치면 가장 오래된 것을 폐기한다.
//! 한 정산은 한 번의 상태 변경이다 (`state_version` 한 번, 이벤트 여러 개).

use living_world_domain::ids::ItemId;
use living_world_protocol::{EventBody, ItemRarity, ItemSource, StateVersion};
use living_world_rules::loot::{deposit, hold};

use super::narration;
use crate::world::types::WorldState;

/// 전투 드롭을 정산한다 (`item_gained.source` = `battle`).
pub(super) fn settle_battle_drops(state: &mut WorldState, drops: &[(ItemId, u32)]) {
    settle_drops(state, drops, ItemSource::Battle);
}

/// 드롭을 정산한다. 넣은 것은 `item_gained`, 못 넣은 것은 `loot_pending`, 폐기된 것은 `loot_discarded`.
pub(super) fn settle_drops(state: &mut WorldState, drops: &[(ItemId, u32)], source: ItemSource) {
    if drops.is_empty() {
        return;
    }
    state.state_version = StateVersion(state.state_version.0 + 1);
    for (item, count) in drops {
        let outcome = deposit(
            &mut state.character.inventory,
            &state.catalog.items,
            item,
            *count,
        );
        let name = item_name(state, item);
        if outcome.added > 0 {
            state.append_event(
                narration::item_gained(&name, outcome.added),
                EventBody::ItemGained {
                    item: item.clone(),
                    count: outcome.added,
                    source,
                    rarity: item_rarity(state, item),
                },
            );
        }
        if outcome.overflow > 0 {
            hold_overflow(state, item, &name, outcome.overflow);
        }
    }
}

fn hold_overflow(state: &mut WorldState, item: &ItemId, name: &str, count: u32) {
    // 보류의 `gained_seq` 는 `loot_pending` 이벤트의 순번이다 (이어서 붙는 다음 순번).
    let seq = state.events.last_seq().0 + 1;
    let discarded = hold(&mut state.pending_loot, item, count, seq);
    state.append_event(
        narration::loot_pending(name, count),
        EventBody::LootPending {
            item: item.clone(),
            count,
        },
    );
    for stack in discarded {
        let name = item_name(state, &stack.item);
        state.append_event(
            narration::loot_discarded(&name, stack.count),
            EventBody::LootDiscarded {
                item: stack.item,
                count: stack.count,
            },
        );
    }
}

/// 아이템 이름 (정의에 없으면 ID 그대로).
pub(super) fn item_name(state: &WorldState, item: &ItemId) -> String {
    state
        .catalog
        .items
        .iter()
        .find(|def| &def.id == item)
        .map_or_else(|| item.0.clone(), |def| def.name.clone())
}

/// 아이템 희귀도 (정의에 없거나 희귀도가 없으면 `None`).
pub(super) fn item_rarity(state: &WorldState, item: &ItemId) -> Option<ItemRarity> {
    state
        .catalog
        .items
        .iter()
        .find(|def| &def.id == item)
        .and_then(|def| def.rarity)
        .map(ItemRarity::from)
}
