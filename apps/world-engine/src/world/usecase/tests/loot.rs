//! 전리품 정산: 드롭 굴림 연결, 가방 가득 시 보류, 한 번만 지급, 재시작 뒤 유지.

use living_world_domain::ids::ItemId;
use living_world_domain::item::{DropEntry, DropTable, PENDING_LOOT_LIMIT, PendingLoot};
use living_world_protocol::{BattleResult, EventBody, EventSeq};

use super::outcome::{fight, world};
use crate::world::types::WorldState;
use crate::world::usecase::outcome::apply;

fn id(raw: &str) -> ItemId {
    ItemId::new(raw)
}

/// 늑대가 늘 뼈 2개를 내는 월드.
fn certain_bones() -> WorldState {
    let mut state = world("wolf");
    state.catalog.drop_tables = vec![DropTable {
        species: state
            .catalog
            .species
            .iter()
            .find(|s| s.id.0 == "wolf")
            .unwrap()
            .id
            .clone(),
        rolls: 1,
        nothing: 0,
        entries: vec![DropEntry {
            item: id("bone"),
            weight: 1,
            min: 2,
            max: 2,
        }],
    }];
    state
}

fn kinds(state: &WorldState) -> Vec<&'static str> {
    state
        .events
        .since(EventSeq(0))
        .iter()
        .filter_map(|event| match event.body {
            EventBody::ItemGained { .. } => Some("gained"),
            EventBody::LootPending { .. } => Some("pending"),
            EventBody::LootDiscarded { .. } => Some("discarded"),
            _ => None,
        })
        .collect()
}

#[test]
fn a_victory_puts_the_rolled_drops_in_the_bag_with_item_gained() {
    let mut state = certain_bones();
    let before = state.character.inventory.count(&id("bone"));
    let report = fight(&mut state, &[]);
    assert!(matches!(report.end.result, BattleResult::Victory { .. }));
    apply(&mut state, &report);
    assert_eq!(state.character.inventory.count(&id("bone")), before + 2);
    assert_eq!(kinds(&state), vec!["gained"]);
    assert!(state.pending_loot.is_empty());
}

#[test]
fn the_same_battle_is_paid_only_once() {
    let mut state = certain_bones();
    let report = fight(&mut state, &[]);
    apply(&mut state, &report);
    apply(&mut state, &report);
    assert_eq!(state.character.inventory.count(&id("bone")), 2);
    assert_eq!(kinds(&state), vec!["gained"]);
}

#[test]
fn the_same_seed_and_battle_id_roll_the_same_drops() {
    let drops = |seed: u64| {
        let mut state = certain_bones();
        state.world_seed = seed;
        state.catalog.drop_tables[0].entries[0].max = 6;
        state.catalog.drop_tables[0].entries[0].min = 1;
        state.catalog.drop_tables[0].rolls = 4;
        let report = fight(&mut state, &[]);
        apply(&mut state, &report);
        state.character.inventory.count(&id("bone"))
    };
    assert_eq!(drops(5), drops(5));
}

#[test]
fn a_full_bag_holds_the_loot_as_pending_instead_of_losing_it() {
    let mut state = certain_bones();
    state.character.inventory.capacity = state.character.inventory.used_slots() as u32;
    let report = fight(&mut state, &[]);
    apply(&mut state, &report);
    assert_eq!(state.character.inventory.count(&id("bone")), 0);
    assert_eq!(state.pending_loot.len(), 1);
    assert_eq!(
        (
            state.pending_loot[0].item.clone(),
            state.pending_loot[0].count
        ),
        (id("bone"), 2)
    );
    assert_eq!(kinds(&state), vec!["pending"]);
    // 보류의 순번은 `loot_pending` 이벤트의 순번이다.
    let seq = state
        .events
        .since(EventSeq(0))
        .iter()
        .find(|event| matches!(event.body, EventBody::LootPending { .. }))
        .unwrap()
        .seq;
    assert_eq!(state.pending_loot[0].gained_seq, seq.0);
}

#[test]
fn a_part_that_fits_goes_to_the_bag_and_the_rest_is_pending() {
    let mut state = certain_bones();
    // 가방은 포션 한 칸만 차 있고 한 칸이 남는다 → 뼈 2개가 한 칸에 들어간다.
    state.character.inventory.capacity = state.character.inventory.used_slots() as u32 + 1;
    state.catalog.drop_tables[0].entries[0].min = 60;
    state.catalog.drop_tables[0].entries[0].max = 60;
    let report = fight(&mut state, &[]);
    apply(&mut state, &report);
    assert_eq!(state.character.inventory.count(&id("bone")), 50);
    assert_eq!(state.pending_loot[0].count, 10);
    assert_eq!(kinds(&state), vec!["gained", "pending"]);
}

#[test]
fn pending_over_the_limit_discards_the_oldest() {
    let mut state = certain_bones();
    state.character.inventory.capacity = 0;
    for n in 0..PENDING_LOOT_LIMIT {
        state.pending_loot.push(PendingLoot {
            item: id(&format!("old_{n}")),
            count: 1,
            gained_seq: n as u64,
        });
    }
    let report = fight(&mut state, &[]);
    apply(&mut state, &report);
    assert_eq!(state.pending_loot.len(), PENDING_LOOT_LIMIT);
    assert_eq!(state.pending_loot[0].item, id("old_1"));
    assert_eq!(state.pending_loot.last().unwrap().item, id("bone"));
    assert_eq!(kinds(&state), vec!["pending", "discarded"]);
}

#[test]
fn all_loot_events_of_one_settlement_share_one_state_version() {
    let mut state = certain_bones();
    state.character.inventory.capacity = state.character.inventory.used_slots() as u32;
    let report = fight(&mut state, &[]);
    apply(&mut state, &report);
    let versions: Vec<_> = state
        .events
        .since(EventSeq(0))
        .iter()
        .filter(|event| matches!(event.body, EventBody::LootPending { .. }))
        .map(|event| event.state_version)
        .collect();
    assert_eq!(versions, vec![state.state_version]);
}

#[test]
fn the_builtin_world_rolls_drops_for_every_species() {
    let state = world("orc_scout");
    for species in &state.catalog.species {
        assert!(
            state.catalog.drops(&species.id).is_some(),
            "{}",
            species.id.0
        );
    }
}
