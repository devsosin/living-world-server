//! 스냅샷 조회.

use std::sync::Arc;

use living_world_domain::monster::UnitTraitDef;
use living_world_domain::time::GameTime;
use living_world_domain::unit::UNIT_SKILLS;
use living_world_protocol::{
    ArmyView, Catalog, CharacterView, EquipmentView, EventSeq, InventoryView, ItemDef, PendingLoot,
    Snapshot, UnitJobView, UnitSkillDef, WorldClock,
};
use living_world_rules::growth::level_cap;
use living_world_rules::variant::describe;

use super::settle::settle_due;
use super::upkeep::SECONDS_PER_DAY;
use super::{
    auto_train, dialogue, discover, dungeon, effective, explore, feed, formation, growth, nearby,
    npc, offers, quest, recovery, rest, resume, shop, skills, special, stage, stats, tavern,
    unit_combat, unit_skill_order, upkeep, view,
};
use crate::clock::{Clock, ClockReading};
use crate::world::errors::WorldError;
use crate::world::faction::world_view;
use crate::world::repository::WorldStore;
use crate::world::types::WorldState;

/// 지금의 확정 상태, 가능한 행동, 마지막 이벤트 순번.
pub(in crate::world) async fn snapshot(
    store: &WorldStore,
    clock: Arc<dyn Clock>,
) -> Result<Snapshot, WorldError> {
    store
        .run(move |state| {
            let now = clock.now();
            settle_due(state, now.game_time);
            build(state, now)
        })
        .await
}

/// 부대 스냅샷: 포획 몬스터와 스탯 시트가 있는 유닛에는 플레이어 레벨 기준 `level_cap` 을 채운다.
pub(in crate::world) fn army_view(state: &WorldState, now: GameTime) -> ArmyView {
    let mut view = ArmyView::from(&recovery::army_at(state, now));
    let cap = level_cap(state.character.level);
    for unit in &mut view.units {
        unit.unit.upkeep.morale = Some(unit.unit.upkeep.morale_or_default());
        if unit.species.is_some() {
            unit.can_feed = Some(feed::can_feed(state, &unit.unit, now));
        }
        if unit.species.is_some() || unit.unit.sheet.is_active() {
            unit.level_cap = Some(cap);
        }
        unit.attributes = unit_combat::entries(state, &unit.unit);
        unit.job = UnitJobView::of(
            &unit.unit,
            &state.catalog.unit_jobs,
            now.0 / SECONDS_PER_DAY,
        )
        .map(Box::new);
        if let Some(job) = unit_skill_order::job_of(state, &unit.unit) {
            unit.skill_order = Some(unit_skill_order::order_of(state, &unit.unit));
            unit.skill_options = job
                .skill_options()
                .iter()
                .map(|id| (*id).to_owned())
                .collect();
            unit.skill_slots = Some(job.skill_slots());
        }
    }
    view.upkeep_preview = upkeep::preview(state);
    view
}

/// 액터 안에서 지금 상태의 스냅샷을 만든다 (만기 작업은 먼저 처리해 둔다).
pub(super) fn build(state: &WorldState, now: ClockReading) -> Snapshot {
    Snapshot {
        seq: state.events.last_seq(),
        state_version: state.state_version,
        clock: WorldClock {
            game_time_seconds: now.game_time,
            time_scale: now.time_scale,
            server_time_ms: now.server_time_ms,
        },
        map: state.map.clone(),
        character: character_view(state, now),
        army: army_view(state, now.game_time),
        pending_tamed: state.pending.clone(),
        tactic: state.tactic,
        movement: view::movement_view(state, now.game_time),
        encounter: state.encounter.clone(),
        available_actions: view::available_ids(state, now.game_time),
        world: Some(world_view(&state.politics, state.character.id)),
        nearby: nearby::view(state, now.game_time),
        rest: rest::view(state),
        paused_move: resume::paused_view(state),
        catalog: Some(catalog_view(state)),
        pending_loot: pending_loot_view(state),
        places: discover::places_view(state, now.game_time),
        dungeon: dungeon::snapshot(state, now.game_time),
        dungeon_entrances: dungeon::entrances(state, now.game_time),
        shop: shop::view(state),
        tavern: tavern::view(state),
        codex_rev: Some(state.codex.rev()),
        formation: Some(formation::view(state)),
        special_actions: special::view(state, now.game_time),
        exploration: explore::view(state, now.game_time),
        npcs_here: npc::view(state),
        class_offers: state.offers.clone(),
        locked_class_offers: offers::locked_view(state),
        quests: quest::views(state),
        dialogue: dialogue::open_view(state, now.game_time),
        ai: Some(state.ai.view()),
    }
}

/// 보류 전리품의 와이어 모양 (오래된 것부터).
fn pending_loot_view(state: &WorldState) -> Vec<PendingLoot> {
    state
        .pending_loot
        .iter()
        .map(|loot| PendingLoot {
            item: loot.item.clone(),
            count: loot.count,
            gained_seq: EventSeq(loot.gained_seq),
        })
        .collect()
}

/// 캐릭터: 도메인 값에 칸 수·장비·장비 반영 능력치를 붙인다.
fn character_view(state: &WorldState, now: ClockReading) -> CharacterView {
    let character = recovery::character_at(state, now.game_time);
    let mut view = CharacterView::from(&character);
    view.inventory = InventoryView::new(&character.inventory, Some(character.inventory.capacity));
    view.equipment = Some(EquipmentView::from(&character.equipment));
    view.effective_stats = Some(effective::stats(state));
    view.taming = skills::taming_mastery(&character);
    view.skill_progress = skills::progress_view(&character);
    view.weapon_proficiency = skills::proficiency_view(&character);
    view.passives = skills::passives_view(&character);
    view.training = skills::training_view(&character, now.game_time);
    view.auto_training = auto_train::session_view(state);
    view.training_window = stage::view(state);
    view.starting_weapon_chosen = character.starting_weapon_chosen;
    view.starting_weapon_options = growth::weapon_options(state);
    view.class_options = growth::class_options(state);
    view.base_stats = stats::stat_view(state);
    view.attributes = stats::attribute_view(state);
    view
}

/// 정의 묶음: 아이템 전부 (발견한 스킬 정의는 스킬 서비스가 채운다).
pub(super) fn catalog_view(state: &WorldState) -> Catalog {
    Catalog {
        items: state.catalog.items.iter().map(ItemDef::from).collect(),
        skills: skills::catalog_view(state),
        unit_skills: UNIT_SKILLS.iter().map(UnitSkillDef::from).collect(),
        unit_traits: state
            .catalog
            .variant_traits
            .iter()
            .map(|def| UnitTraitDef {
                id: def.id.clone(),
                species: def.species.clone(),
                name: def.name.clone(),
                description: describe(def, None),
            })
            .collect(),
    }
}
