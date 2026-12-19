//! 부대 유닛 스탯 배분 `allocate_unit_stat`·용병 희귀도·경험치 (design/33 "부대 유닛의 스탯과 직업", SRV-366).

use living_world_domain::EntityId;
use living_world_domain::attributes::Attributes;
use living_world_domain::character::exp_for_level;
use living_world_domain::ids::LocationId;
use living_world_domain::stats::{BaseStats, StatId};
use living_world_domain::unit::{
    MercenaryPreset, Tavern, Unit, UnitKind, UnitRarity, UnitStatSheet,
};
use living_world_protocol::{ActionId, ActionRequest, ErrorCode, EventBody, EventSeq, UnitView};
use living_world_rules::army::roll_hire;
use living_world_rules::growth::grant_xp;
use living_world_rules::random::SeededRandom;

use super::fixture::{Fixture, fixture, request};
use super::outcome::soldier;
use crate::world::errors::WorldError;
use crate::world::usecase::engage::setup::prepare;
use crate::world::usecase::snapshot;

fn stats4(strength: u32, vitality: u32, agility: u32, intellect: u32) -> BaseStats {
    BaseStats {
        strength,
        vitality,
        agility,
        intellect,
    }
}

fn preset(id: &str, with_sheet: bool) -> MercenaryPreset {
    MercenaryPreset {
        id: id.into(),
        name: "방패병".into(),
        stats: Attributes {
            max_hp: 80,
            max_mp: 0,
            attack: 6,
            defense: 8,
            accuracy: 4,
            evasion: 2,
        },
        wage: 8,
        signing_fee: 10,
        required_level: 1,
        job: with_sheet.then(|| "shield_1".to_owned()),
        rolled_job: false,
    }
}

/// 성문 주점(후보: 시트 있는 방패병, 옛 방식 약탈병)과 넉넉한 금화.
async fn world() -> Fixture {
    let fx = fixture();
    fx.store
        .run(|state| {
            state.catalog.taverns = vec![Tavern {
                id: "gate_tavern".into(),
                location: LocationId::new("gate"),
                candidates: vec![preset("shield_soldier", true), preset("old_raider", false)],
            }];
            state.character.gold = 100_000;
        })
        .await
        .unwrap();
    fx
}

async fn act(fx: &Fixture, mut req: ActionRequest) -> Result<(), WorldError> {
    req.expected_state_version = fx.version().await;
    fx.act(req).await
}

fn code(result: Result<(), WorldError>) -> ErrorCode {
    match result {
        Err(WorldError::Rejected(error)) => error.code,
        other => panic!("거절이어야 한다: {other:?}"),
    }
}

fn allocate(unit: u64, stat: &str, key: &str) -> ActionRequest {
    let mut req = request(ActionId::AllocateUnitStat, Some(&unit.to_string()), 0, key);
    req.choice_id = Some(stat.into());
    req
}

async fn hire(fx: &Fixture, id: &str, key: &str) -> Unit {
    act(fx, request(ActionId::RecruitMercenary, Some(id), 0, key))
        .await
        .unwrap();
    fx.store
        .run(|state| state.army.units().last().cloned().unwrap())
        .await
        .unwrap()
}

/// 용병에게 레벨 `level` 의 경험치를 준다 (플레이어 레벨 상한을 같이 올린다).
async fn level_to(fx: &Fixture, id: u64, level: u32) {
    fx.store
        .run(move |state| {
            state.character.level = state.character.level.max(level);
            let unit = state.army.get_mut(EntityId(id)).unwrap();
            grant_xp(unit, None, &[], exp_for_level(level), level);
        })
        .await
        .unwrap();
}

async fn events(fx: &Fixture) -> Vec<EventBody> {
    fx.store
        .run(|state| state.events.since(EventSeq(0)))
        .await
        .unwrap()
        .into_iter()
        .map(|event| event.body)
        .collect()
}

async fn view_of(fx: &Fixture, id: u64) -> UnitView {
    snapshot(&fx.store, fx.clock.clone(), Default::default())
        .await
        .unwrap()
        .army
        .units
        .into_iter()
        .find(|unit| unit.unit.id == EntityId(id))
        .unwrap()
}

#[tokio::test]
async fn a_hired_mercenary_gets_a_world_rng_rarity_and_a_sheet_in_the_snapshot() {
    let fx = world().await;
    // 희귀도는 고용 때 월드 난수에서 굴린다: 고용 직전의 난수 상태로 같은 값을 미리 구한다.
    let expected = fx
        .store
        .run(|state| roll_hire(&mut SeededRandom::from_state(state.rng.state())).rarity)
        .await
        .unwrap();
    let unit = hire(&fx, "shield_soldier", "h1").await;
    assert_eq!(unit.sheet.rarity, Some(expected));
    let view = view_of(&fx, unit.id.0).await;
    assert_eq!(view.stat_entries.len(), 4);
    assert_eq!(view.unspent_points, Some(0));
    assert_eq!(view.unit.stats, unit.sheet.derived(1).unwrap());
    assert_eq!(view.level_cap, Some(fx_player_level(&fx).await));
    // 옛 방식 후보는 시트가 없고 JSON 에도 새 키가 없다.
    let legacy = hire(&fx, "old_raider", "h2").await;
    let legacy_view = view_of(&fx, legacy.id.0).await;
    let json = serde_json::to_value(&legacy_view).unwrap();
    for key in ["rarity", "base_stats", "stat_entries", "unspent_points"] {
        assert!(json.get(key).is_none(), "{key}");
    }
}

async fn fx_player_level(fx: &Fixture) -> u32 {
    fx.store.run(|state| state.character.level).await.unwrap()
}

#[tokio::test]
async fn allocating_spends_one_point_updates_the_cache_and_emits_the_event() {
    let fx = world().await;
    let unit = hire(&fx, "shield_soldier", "h").await;
    // 포인트가 없으면 NO_UNSPENT_POINTS.
    assert_eq!(
        code(act(&fx, allocate(unit.id.0, "str", "a0")).await),
        ErrorCode::NoUnspentPoints
    );
    level_to(&fx, unit.id.0, 9).await;
    let before = view_of(&fx, unit.id.0).await;
    let points = before.unspent_points.unwrap();
    assert!(points > 0);
    assert!(
        snapshot(&fx.store, fx.clock.clone(), Default::default())
            .await
            .unwrap()
            .available_actions
            .contains(&ActionId::AllocateUnitStat)
    );
    act(&fx, allocate(unit.id.0, "vit", "a1")).await.unwrap();
    let after = view_of(&fx, unit.id.0).await;
    assert_eq!(after.unspent_points, Some(points - 1));
    assert_eq!(after.unit.sheet.allocated.vitality, 1);
    assert_eq!(after.unit.stats.max_hp, before.unit.stats.max_hp + 6);
    let event = events(&fx).await.into_iter().last().unwrap();
    let EventBody::UnitStatAllocated {
        unit_id,
        stat,
        unspent_points,
        changes,
    } = event
    else {
        panic!("{event:?}");
    };
    assert_eq!(
        (unit_id, stat, unspent_points),
        (unit.id, StatId::Vit, points - 1)
    );
    assert!(
        changes
            .iter()
            .any(|change| change.after == change.before + 6)
    );
}

#[tokio::test]
async fn the_same_request_twice_spends_one_point() {
    let fx = world().await;
    let unit = hire(&fx, "shield_soldier", "h").await;
    level_to(&fx, unit.id.0, 9).await;
    let req = allocate(unit.id.0, "str", "same");
    let version = fx.version().await;
    let mut first = req.clone();
    first.expected_state_version = version;
    let a = fx.act(first.clone()).await;
    // 같은 키·같은 요청: 버전이 올랐어도 첫 응답을 돌려주고 포인트는 한 번만 쓴다.
    let b = fx.act(first).await;
    assert!(a.is_ok() && b.is_ok());
    let view = view_of(&fx, unit.id.0).await;
    assert_eq!(view.unit.sheet.allocated.strength, 1);
    assert_eq!(
        events(&fx)
            .await
            .iter()
            .filter(|event| matches!(event, EventBody::UnitStatAllocated { .. }))
            .count(),
        1
    );
}

#[tokio::test]
async fn invalid_requests_are_rejected_and_change_nothing() {
    let fx = world().await;
    let unit = hire(&fx, "shield_soldier", "h").await;
    let legacy = hire(&fx, "old_raider", "h2").await;
    level_to(&fx, unit.id.0, 9).await;
    let version = fx.version().await;
    // 모르는 유닛·모르는 스탯.
    assert_eq!(
        code(act(&fx, allocate(9_999, "str", "x1")).await),
        ErrorCode::TargetNotFound
    );
    assert_eq!(
        code(act(&fx, allocate(unit.id.0, "luck", "x2")).await),
        ErrorCode::TargetNotFound
    );
    // amount 2.
    let mut two = allocate(unit.id.0, "str", "x3");
    two.amount = Some(2);
    assert_eq!(code(act(&fx, two).await), ErrorCode::InvalidAction);
    // 시트 없는 유닛.
    assert_eq!(
        code(act(&fx, allocate(legacy.id.0, "str", "x4")).await),
        ErrorCode::InvalidAction
    );
    assert_eq!(fx.version().await, version);
    assert_eq!(
        view_of(&fx, unit.id.0).await.unit.sheet.allocated,
        BaseStats::ZERO
    );
}

#[tokio::test]
async fn a_capped_stat_is_rejected_with_the_points_left_unspent() {
    let fx = world().await;
    let unit = hire(&fx, "shield_soldier", "h").await;
    // 전설(성장 ×2)은 자동 성장이 상한에 먼저 닿는다: 레벨 11 의 힘 상한은 5 + (8 + 10) = 23.
    fx.store
        .run(move |state| {
            let unit = state.army.get_mut(unit.id).unwrap();
            unit.sheet.rarity = Some(UnitRarity::Legendary);
            unit.sheet.growth_milli = Some(stats4(800, 900, 200, 0));
        })
        .await
        .unwrap();
    level_to(&fx, unit.id.0, 11).await;
    let mut allocated = 0;
    loop {
        match act(&fx, allocate(unit.id.0, "str", &format!("s{allocated}"))).await {
            Ok(()) => allocated += 1,
            Err(error) => {
                assert_eq!(code(Err(error)), ErrorCode::InvalidAction);
                break;
            }
        }
        assert!(allocated < 20);
    }
    assert!(allocated > 0);
    let view = view_of(&fx, unit.id.0).await;
    assert!(view.stat_entries[0].capped);
    assert!(view.unspent_points.unwrap() > 0);
    // 다른 스탯에는 쓸 수 있다.
    act(&fx, allocate(unit.id.0, "vit", "other")).await.unwrap();
}

#[tokio::test]
async fn allocation_is_refused_in_battle_and_in_a_dungeon_run() {
    use living_world_domain::character::{DungeonRun, RunStatus};
    use living_world_domain::ids::{DungeonId, RoomId};
    let fx = world().await;
    let unit = hire(&fx, "shield_soldier", "h").await;
    level_to(&fx, unit.id.0, 9).await;
    fx.store.run(|state| state.engaging = true).await.unwrap();
    assert_eq!(
        code(act(&fx, allocate(unit.id.0, "str", "b1")).await),
        ErrorCode::InBattle
    );
    fx.store.run(|state| state.engaging = false).await.unwrap();
    fx.store
        .run(|state| {
            state.character.dungeon_run = Some(DungeonRun {
                dungeon: DungeonId::new("abandoned_mine"),
                run_id: 1,
                current_room: RoomId::new("room_1"),
                room_resolved: false,
                cleared_rooms: Vec::new(),
                rest_used: false,
                exp_gained: 0,
                gold_gained: 0,
                items_gained: Vec::new(),
                mastery_at_entry: Vec::new(),
                retry_after: None,
                status: RunStatus::Active,
            });
        })
        .await
        .unwrap();
    assert_eq!(
        code(act(&fx, allocate(unit.id.0, "str", "d1")).await),
        ErrorCode::InvalidAction
    );
    // 던전 안에서는 가능한 행동 목록에도 없다.
    let snap = snapshot(&fx.store, fx.clock.clone(), Default::default())
        .await
        .unwrap();
    assert!(!snap.available_actions.contains(&ActionId::AllocateUnitStat));
}

#[tokio::test]
async fn a_hired_mercenary_with_a_sheet_levels_up_from_a_won_battle() {
    use super::outcome::{fight, world as battle_world};
    use crate::world::usecase::outcome::apply;
    let mut state = battle_world("orc_scout");
    for def in &mut state.catalog.species {
        def.exp_reward = 1460;
    }
    state.character.exp = 0;
    state.character.level = 1;
    let mut merc = soldier(777);
    merc.kind = UnitKind::Mercenary;
    merc.sheet = UnitStatSheet::new(
        UnitRarity::Epic,
        stats4(5, 11, 2, 0),
        stats4(500, 900, 200, 0),
    );
    merc.growth.level = Some(1);
    merc.growth.xp = Some(0);
    merc.stats = merc.sheet.derived(1).unwrap();
    merc.hp = merc.stats.max_hp;
    state.army.try_add(merc).unwrap();
    let report = fight(&mut state, &[]);
    apply(&mut state, &report);
    let unit = state.army.get(EntityId(777)).unwrap();
    assert!(unit.growth.xp_or_default() > 0);
    let level = unit.growth.level_or_default();
    assert!(level > 1, "레벨이 올랐다");
    assert_eq!(unit.stats, unit.sheet.derived(level).unwrap());
    assert_eq!(
        unit.sheet.unspent_points(level),
        unit.sheet.earned_points(level)
    );
    assert!(state.events.since(EventSeq(0)).iter().any(|event| matches!(
        event.body,
        EventBody::UnitLevelUp { unit_id, .. } if unit_id == EntityId(777)
    )));
}

#[test]
fn a_captured_wolf_with_the_species_sheet_levels_up_through_the_sheet_and_keeps_bond() {
    use living_world_domain::ids::MonsterSpeciesId;
    use living_world_rules::army::{refresh_sheet_stats, unit_from_tamed};
    use living_world_rules::capture::TamedMonster;

    use super::monsters::with_wolf;
    use super::outcome::fight;
    use crate::world::usecase::outcome::apply;

    let mut state = with_wolf(1460);
    let species = state
        .catalog
        .species(&MonsterSpeciesId::new("wolf"))
        .unwrap()
        .clone();
    assert!(species.base_stats.is_some(), "시드의 늑대는 스탯 표가 있다");
    let tamed = TamedMonster {
        id: EntityId(601),
        species: Some(species.id.clone()),
        stats: species.stats,
        hp: species.stats.max_hp,
        tick: 0,
        variant: None,
        tamer: None,
    };
    state.army.remove(EntityId(601));
    let mut unit = unit_from_tamed(&tamed, Some(&species), &[]);
    // 표 값 그대로면 이 시험의 전투에서 쓰러질 수 있어, 체력 기본값을 키워 끝까지 서 있게 한다.
    unit.sheet.base_stats.as_mut().unwrap().vitality += 20;
    refresh_sheet_stats(&mut unit, &[]);
    unit.hp = unit.stats.max_hp;
    state.army.try_add(unit).unwrap();
    let report = fight(&mut state, &[]);
    apply(&mut state, &report);
    let unit = state.army.get(EntityId(601)).unwrap();
    let level = unit.growth.level_or_default();
    assert!(level > 1);
    assert_eq!(unit.stats, unit.sheet.derived(level).unwrap());
    assert!(unit.growth.bond_or_default() > 20, "승리 유대감은 그대로");
}

#[tokio::test]
async fn sheet_units_carry_the_three_combat_attributes_into_the_snapshot_and_the_battle() {
    use living_world_domain::attributes::AttributeId;
    use living_world_rules::attributes::unit_combat_derived;
    let fx = world().await;
    let unit = hire(&fx, "shield_soldier", "c1").await;
    let legacy = hire(&fx, "old_raider", "c2").await;
    let view = view_of(&fx, unit.id.0).await;
    let agility = unit.sheet.totals(1).unwrap().agility;
    let expected = unit_combat_derived(agility, 100);
    let ids: Vec<AttributeId> = view.attributes.iter().map(|entry| entry.id).collect();
    assert_eq!(
        ids,
        [
            AttributeId::CritChance,
            AttributeId::MoveSpeed,
            AttributeId::AttackSpeed
        ]
    );
    assert_eq!(view.attributes[0].value, expected.crit_basis_points);
    assert_eq!(view.attributes[2].value, expected.attack_speed_percent);
    // 시트가 없는 유닛은 속성이 없고 JSON 에도 키가 없다.
    let legacy_json = serde_json::to_value(view_of(&fx, legacy.id.0).await).unwrap();
    assert!(legacy_json.get("attributes").is_none());
    // 전투 설정에도 같은 값이 실리고, 시트 없는 유닛은 기본값이다.
    let setup = fx
        .store
        .run(move |state| {
            state.encounter = Some(super::outcome::world("orc_scout").encounter.unwrap());
            prepare(state).map(|request| request.setup)
        })
        .await
        .unwrap()
        .unwrap();
    let combat = |id: EntityId| setup.unit_combat.iter().find(|(unit, _)| *unit == id);
    let (_, carried) = combat(unit.id).expect("시트 유닛은 전투 입력을 싣는다");
    assert_eq!(carried.crit_basis_points, expected.crit_basis_points);
    assert_eq!(carried.attack_speed_percent, expected.attack_speed_percent);
    assert!(combat(legacy.id).is_none());
}

#[tokio::test]
async fn battle_setup_carries_attack_ranges_from_the_weapon_and_the_job_line() {
    use living_world_domain::ids::ItemId;
    let fx = fixture();
    fx.store
        .run(|state| {
            state.catalog.taverns = vec![Tavern {
                id: "gate_tavern".into(),
                location: LocationId::new("gate"),
                candidates: vec![
                    MercenaryPreset {
                        job: Some("scout_1".to_owned()),
                        ..preset("scout_soldier", true)
                    },
                    preset("shield_soldier", true),
                ],
            }];
            state.character.gold = 100_000;
            state.character.equipment.weapon = Some(ItemId::new("hunting_bow"));
        })
        .await
        .unwrap();
    let scout = hire(&fx, "scout_soldier", "c1").await;
    let shield = hire(&fx, "shield_soldier", "c2").await;
    let (player, setup) = fx
        .store
        .run(move |state| {
            state.encounter = Some(super::outcome::world("orc_scout").encounter.unwrap());
            let player = state.character.id;
            prepare(state).map(|request| (player, request.setup))
        })
        .await
        .unwrap()
        .unwrap();
    let range = |id: EntityId| setup.unit_ranges.iter().find(|(unit, _)| *unit == id);
    // 활 아이템의 `attack_range`(5), 척후 라인은 활과 같은 값, 근접 유닛·적은 싣지 않는다(기본 근접).
    assert_eq!(range(player).map(|(_, r)| *r), Some(5.0));
    assert_eq!(range(scout.id).map(|(_, r)| *r), Some(5.0));
    assert!(range(shield.id).is_none());
    assert_eq!(setup.unit_ranges.len(), 2);
}

#[tokio::test]
async fn battle_setup_carries_the_level_of_sheet_units_only() {
    let fx = world().await;
    let sheet = hire(&fx, "shield_soldier", "c1").await;
    let legacy = hire(&fx, "old_raider", "c2").await;
    level_to(&fx, sheet.id.0, 4).await;
    let setup = fx
        .store
        .run(move |state| {
            state.encounter = Some(super::outcome::world("orc_scout").encounter.unwrap());
            prepare(state).map(|request| request.setup)
        })
        .await
        .unwrap()
        .unwrap();
    let level = |id: EntityId| setup.unit_levels.iter().find(|(unit, _)| *unit == id);
    assert_eq!(level(sheet.id).map(|(_, level)| *level), Some(4));
    assert!(level(legacy.id).is_none(), "시트 없는 용병은 싣지 않는다");
}
