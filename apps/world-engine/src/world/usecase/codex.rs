//! 도감 발견 기록 (design/27, SRV-129): 이미 있는 확정 이벤트에서 조우·획득·발견을 읽어 `state.codex` 에 쓴다.
//! 이벤트를 남기는 길(`WorldState::append_event`)이 `observe` 를 부르므로 기록 지점이 따로 흩어지지 않는다.
//! 옛 저장본·새 월드는 `backfill` 이 가진 것(아이템·스킬·직업·부대·발견한 장소)에서 파생해 채운다.

use living_world_domain::character::{Job, codex_table};
use living_world_domain::unit::{Unit, UnitKind};
use living_world_protocol::EventBody;
use serde::Serialize;

use crate::world::types::WorldState;

/// 이벤트 하나가 알려 주는 발견을 기록한다. 새 항목이 있으면 `true`.
pub(in crate::world) fn observe(state: &mut WorldState, body: &EventBody) -> bool {
    let mut found = false;
    let mut record = |state: &mut WorldState, table: &str, id: &str| {
        found |= state.codex.record(table, id);
    };
    match body {
        EventBody::EncounterStarted {
            encounter,
            npc: false,
            ..
        } => record(state, codex_table::SPECIES, &encounter.species.0),
        EventBody::UnitEnlisted { unit } => record_unit(state, unit, &mut record),
        EventBody::BattleEnded(end) => {
            for tamed in end.tamed.iter().filter_map(|info| info.species.as_ref()) {
                record(state, codex_table::SPECIES, &tamed.0);
            }
        }
        EventBody::ItemGained { item, .. }
        | EventBody::LootPending { item, .. }
        | EventBody::ItemUsed { item, .. }
        | EventBody::StartingWeaponChosen { weapon: item } => {
            record(state, codex_table::ITEMS, &item.0);
        }
        EventBody::ShopTraded {
            item: Some(item), ..
        } => record(state, codex_table::ITEMS, &item.0),
        EventBody::EquipmentChanged { to: Some(item), .. } => {
            record(state, codex_table::ITEMS, &item.0);
        }
        EventBody::SkillDiscovered { skill } | EventBody::SkillSeen { skill, .. } => {
            record(state, codex_table::SKILLS, &skill.0);
        }
        EventBody::ClassChosen { to } | EventBody::ClassAdvanced { to, .. } => {
            if let Some(job) = wire_name(to) {
                record(state, codex_table::CLASSES, &job);
            }
        }
        EventBody::PlaceDiscovered { place } => {
            let dungeons: Vec<String> = state
                .catalog
                .dungeons
                .iter()
                .filter(|dungeon| dungeon.entrance.0 == place.id.0)
                .map(|dungeon| dungeon.id.0.clone())
                .collect();
            for id in dungeons {
                record(state, codex_table::DUNGEONS, &id);
            }
        }
        EventBody::DungeonEntered { dungeon_id, .. } => {
            record(state, codex_table::DUNGEONS, &dungeon_id.0);
        }
        _ => {}
    }
    found
}

/// 가진 것에서 파생할 수 있는 발견을 채운다 (새 월드·옛 저장본). 이미 있는 항목은 그대로다.
pub(in crate::world) fn backfill(state: &mut WorldState) {
    let character = &state.character;
    let mut items: Vec<String> = character
        .inventory
        .stacks
        .iter()
        .map(|stack| stack.item.0.clone())
        .collect();
    items.extend(character.equipment.worn().map(|item| item.0.clone()));
    items.extend(state.pending_loot.iter().map(|loot| loot.item.0.clone()));
    let skills: Vec<String> = character
        .skills
        .iter()
        .map(|skill| skill.0.clone())
        .collect();
    let classes: Vec<String> = [Some(character.job), character.class_base]
        .into_iter()
        .flatten()
        .filter(|job| *job != Job::Adventurer)
        .filter_map(|job| wire_name(&job))
        .collect();
    let species: Vec<String> = state
        .army
        .units()
        .iter()
        .chain(state.pending.units())
        .filter_map(captured_species)
        .collect();
    let dungeons: Vec<String> = state
        .catalog
        .dungeons
        .iter()
        .filter(|dungeon| {
            character.discovered_places.contains(&dungeon.entrance)
                || character
                    .dungeon_cooldowns
                    .iter()
                    .any(|c| c.dungeon == dungeon.id)
        })
        .map(|dungeon| dungeon.id.0.clone())
        .collect();
    for (table, ids) in [
        (codex_table::ITEMS, items),
        (codex_table::SKILLS, skills),
        (codex_table::CLASSES, classes),
        (codex_table::SPECIES, species),
        (codex_table::DUNGEONS, dungeons),
    ] {
        for id in ids {
            state.codex.record(table, &id);
        }
    }
}

fn record_unit(
    state: &mut WorldState,
    unit: &Unit,
    record: &mut impl FnMut(&mut WorldState, &str, &str),
) {
    if let Some(species) = captured_species(unit) {
        record(state, codex_table::SPECIES, &species);
    }
}

fn captured_species(unit: &Unit) -> Option<String> {
    match &unit.kind {
        UnitKind::CapturedMonster { species } => Some(species.0.clone()),
        UnitKind::Mercenary | UnitKind::Soldier => None,
    }
}

/// serde 로 직렬화한 문자열 이름 (`warrior` 같은 서버 ID).
fn wire_name(value: &impl Serialize) -> Option<String> {
    serde_json::to_value(value)
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
}
