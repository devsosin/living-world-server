use super::*;
use crate::EntityId;
use crate::attributes::Attributes;
use crate::ids::MonsterSpeciesId;
use crate::stats::{BaseStats, StatId};

fn unit(id: u64) -> Unit {
    Unit {
        id: EntityId(id),
        name: format!("unit-{id}"),
        kind: UnitKind::CapturedMonster {
            species: MonsterSpeciesId::new("wolf"),
        },
        stats: Attributes {
            max_hp: 10,
            max_mp: 0,
            attack: 1,
            defense: 1,
            accuracy: 1,
            evasion: 1,
        },
        hp: 10,
        status: UnitStatus::Ready,
        growth: Default::default(),
        upkeep: Default::default(),
        sheet: Default::default(),
    }
}

#[test]
fn empty_army_is_zero_of_eight() {
    let army = Army::empty();
    assert_eq!((army.used_slots(), army.capacity()), (0, 8));
}

#[test]
fn ninth_unit_is_rejected_and_returned_with_its_id() {
    let mut army = Army::empty();
    for id in 1..=8 {
        army.try_add(unit(id)).unwrap();
    }
    let error = army.try_add(unit(9)).unwrap_err();
    assert_eq!(error, ArmyError::Full(Box::new(unit(9))));
    assert_eq!(army.used_slots(), 8);
}

#[test]
fn duplicate_unit_id_is_rejected() {
    let mut army = Army::empty();
    army.try_add(unit(1)).unwrap();
    assert_eq!(
        army.try_add(unit(1)),
        Err(ArmyError::DuplicateUnit(EntityId(1)))
    );
}

#[test]
fn deserializing_an_overfull_army_fails() {
    let units: Vec<Unit> = (1..=13).map(unit).collect();
    let json = serde_json::json!({ "units": units }).to_string();
    assert!(serde_json::from_str::<Army>(&json).is_err());
}

#[test]
fn army_roundtrips_through_json() {
    let mut army = Army::empty();
    army.try_add(unit(1)).unwrap();
    let json = serde_json::to_string(&army).unwrap();
    assert_eq!(serde_json::from_str::<Army>(&json).unwrap(), army);
}

#[test]
fn pending_holds_three_and_releases_the_oldest_on_the_fourth() {
    let mut pending = PendingTamed::empty();
    for id in 1..=3 {
        assert_eq!(pending.hold(unit(id)), Ok(None));
    }
    let evicted = pending.hold(unit(4)).unwrap().unwrap();
    assert_eq!(evicted.id, EntityId(1));
    let ids: Vec<_> = pending.units().iter().map(|u| u.id.0).collect();
    assert_eq!(ids, vec![2, 3, 4]);
    assert!(pending.hold(unit(4)).is_err());
}

#[test]
fn old_saves_without_growth_fields_open_as_level_one() {
    let json = serde_json::to_value(unit(3)).unwrap();
    for key in ["level", "xp", "bond", "skills"] {
        assert!(json.get(key).is_none(), "{key}");
    }
    let parsed: Unit = serde_json::from_value(json).unwrap();
    assert_eq!(parsed.growth, UnitGrowth::default());
    assert_eq!(
        (
            parsed.growth.level_or_default(),
            parsed.growth.xp_or_default(),
            parsed.growth.bond_or_default()
        ),
        (1, 0, 20)
    );
}

#[test]
fn fresh_growth_is_level_one_xp_zero_bond_twenty_and_roundtrips_flat() {
    let mut tamed = unit(4);
    tamed.growth = UnitGrowth::fresh();
    let json = serde_json::to_value(&tamed).unwrap();
    assert_eq!(
        (
            json["level"].as_u64(),
            json["xp"].as_u64(),
            json["bond"].as_u64()
        ),
        (Some(1), Some(0), Some(20))
    );
    assert_eq!(serde_json::from_value::<Unit>(json).unwrap(), tamed);
}

#[test]
fn command_cap_follows_the_level_up_to_twelve() {
    let caps = [0, 1, 2, 3, 6, 10, 12, 30].map(slot_cap);
    assert_eq!(caps, [8, 8, 8, 9, 10, 11, 12, 12]);
}

#[test]
fn set_level_grows_the_cap_and_keeps_existing_units() {
    let mut army = Army::empty();
    for id in 1..=8 {
        army.try_add(unit(id)).unwrap();
    }
    assert!(army.try_add(unit(9)).is_err());
    army.set_level(3);
    assert_eq!(army.capacity(), 9);
    army.try_add(unit(9)).unwrap();
    assert_eq!(army.used_slots(), 9);
}

#[test]
fn an_army_saved_beyond_eight_loads_and_old_units_default_to_morale_seventy() {
    let units: Vec<Unit> = (1..=11).map(unit).collect();
    let json = serde_json::json!({ "units": units }).to_string();
    let army: Army = serde_json::from_str(&json).unwrap();
    assert_eq!(army.used_slots(), 11);
    assert_eq!(
        army.get(EntityId(1)).unwrap().upkeep.morale_or_default(),
        70
    );
    // 옛 저장본(사기 필드 없음)은 다시 써도 필드가 늘지 않는다.
    assert!(!json.contains("morale"));
}

fn stats4(strength: u32, vitality: u32, agility: u32, intellect: u32) -> BaseStats {
    BaseStats {
        strength,
        vitality,
        agility,
        intellect,
    }
}

fn sheet(rarity: UnitRarity) -> UnitStatSheet {
    UnitStatSheet::new(rarity, stats4(6, 4, 3, 0), stats4(800, 600, 500, 0))
}

#[test]
fn level_one_totals_are_the_base_for_every_rarity() {
    for rarity in UnitRarity::ALL {
        assert_eq!(sheet(rarity).totals(1), Some(stats4(6, 4, 3, 0)));
    }
}

#[test]
fn growth_follows_the_rarity_multiplier_with_one_floor() {
    // 힘 800/1000 × (레벨 21 − 1): 일반 16, 희귀 ×1.25 = 20, 영웅 ×1.5 = 24, 전설 ×2 = 32 (상한 전의 성장분).
    let growth = |rarity| sheet(rarity).entries(21).unwrap()[0].growth;
    assert_eq!(growth(UnitRarity::Common), 16);
    assert_eq!(growth(UnitRarity::Rare), 20);
    assert_eq!(growth(UnitRarity::Epic), 24);
    assert_eq!(growth(UnitRarity::Legendary), 32);
}

#[test]
fn total_is_capped_by_the_rarity_ratio_of_the_recommended_total() {
    // 레벨 21: 권장 총량(힘) = 6 + 16 + 20 = 42. 전설 성장 6+32 = 38 은 상한 42 안, 배분이 더해지면 상한에 막힌다.
    let mut legendary = sheet(UnitRarity::Legendary);
    legendary.allocated = stats4(20, 0, 0, 0);
    let entry = legendary.entries(21).unwrap()[0];
    assert_eq!((entry.cap, entry.total, entry.capped), (42, 42, true));
    // 일반은 기본 위의 늘어난 몫(36)의 70%: 6 + floor(36 × 0.7) = 31.
    let mut common = sheet(UnitRarity::Common);
    common.allocated = stats4(20, 0, 0, 0);
    let entry = common.entries(21).unwrap()[0];
    assert_eq!((entry.cap, entry.total), (31, 31));
}

#[test]
fn a_unit_never_exceeds_the_player_recommended_total() {
    for rarity in UnitRarity::ALL {
        let mut unit = sheet(rarity);
        unit.allocated = stats4(999, 999, 999, 999);
        for level in [1, 2, 10, 50, 999] {
            let steps = level - 1;
            // 힘: 기본 6 + 성장 0.8/레벨 + 포인트 1/레벨.
            let recommended = 6 + steps * 800 / 1000 + steps;
            assert!(
                unit.totals(level).unwrap().strength <= recommended,
                "{rarity:?} lv{level}"
            );
        }
    }
}

#[test]
fn earned_points_use_the_permille_rate_and_unspent_is_computed() {
    // 레벨 5: 4 단계 → 일반 floor(0.5×4)=2, 희귀 3, 영웅 4, 전설 5.
    let earned = |rarity| sheet(rarity).earned_points(5);
    assert_eq!(earned(UnitRarity::Common), 2);
    assert_eq!(earned(UnitRarity::Rare), 3);
    assert_eq!(earned(UnitRarity::Epic), 4);
    assert_eq!(earned(UnitRarity::Legendary), 5);
    // 레벨 1 은 0, 레벨 3 의 일반은 floor(1.0) = 1.
    assert_eq!(sheet(UnitRarity::Common).earned_points(1), 0);
    assert_eq!(sheet(UnitRarity::Common).earned_points(3), 1);
    let mut unit = sheet(UnitRarity::Epic);
    assert_eq!(unit.unspent_points(5), 4);
    unit.allocate(StatId::Vit, 5).unwrap();
    assert_eq!(unit.unspent_points(5), 3);
    assert_eq!(unit.allocated, stats4(0, 1, 0, 0));
}

#[test]
fn allocating_without_points_is_rejected_and_changes_nothing() {
    let mut unit = sheet(UnitRarity::Common);
    assert_eq!(
        unit.allocate(StatId::Str, 1),
        Err(UnitAllocateError::NoUnspentPoints)
    );
    assert_eq!(unit.allocated, BaseStats::ZERO);
}

#[test]
fn allocation_follows_the_earned_points_and_the_rising_cap() {
    // 힘: 기본 0·성장 0. 레벨 3 권장 2 → 일반 상한 1.
    let mut unit = UnitStatSheet::new(UnitRarity::Common, stats4(0, 0, 0, 0), BaseStats::ZERO);
    // 레벨 5: 얻은 포인트 2, 상한 floor(0.7×4) = 2 → 두 번째까지 가능.
    unit.allocate(StatId::Str, 5).unwrap();
    unit.allocate(StatId::Str, 5).unwrap();
    assert_eq!(unit.unspent_points(5), 0);
    // 레벨 6 (얻은 2 → 2, 같음): 포인트 없음.
    assert_eq!(
        unit.allocate(StatId::Str, 6),
        Err(UnitAllocateError::NoUnspentPoints)
    );
    // 레벨 7: 얻은 3, 힘 상한 floor(0.7 × 6) = 4 → 3번째 가능, 4번째는 포인트 없음.
    unit.allocate(StatId::Str, 7).unwrap();
    assert_eq!(unit.totals(7).unwrap().strength, 3);
}

#[test]
fn capped_stat_rejects_allocation_and_leaves_the_points_unspent() {
    // 전설: 자동 성장이 ×2 라 상한(권장 총량)에 먼저 닿는다. 레벨 11: 얻은 포인트 12, 성장 16, 상한 10 + 8 + 10 = 28.
    let mut unit = UnitStatSheet::new(
        UnitRarity::Legendary,
        stats4(10, 0, 0, 0),
        stats4(800, 0, 0, 0),
    );
    assert_eq!(unit.entries(11).unwrap()[0].cap, 28);
    unit.allocate(StatId::Str, 11).unwrap();
    unit.allocate(StatId::Str, 11).unwrap();
    assert_eq!(unit.totals(11).unwrap().strength, 28);
    assert_eq!(
        unit.allocate(StatId::Str, 11),
        Err(UnitAllocateError::StatCapped)
    );
    assert_eq!(unit.allocated.strength, 2);
    assert_eq!(unit.unspent_points(11), 10);
    // 다른 스탯에는 쓸 수 있다.
    unit.allocate(StatId::Vit, 11).unwrap();
}

#[test]
fn a_legacy_unit_has_no_stat_system() {
    let mut legacy = UnitStatSheet::default();
    assert!(!legacy.is_active());
    assert_eq!(legacy.totals(5), None);
    assert_eq!(legacy.unspent_points(5), 0);
    assert_eq!(
        legacy.allocate(StatId::Str, 5),
        Err(UnitAllocateError::NoStatSystem)
    );
}

#[test]
fn price_scaling_rounds_half_up() {
    assert_eq!(UnitRarity::Common.scale_price(8), 8);
    assert_eq!(UnitRarity::Rare.scale_price(60), 96);
    assert_eq!(UnitRarity::Rare.scale_price(9), 14);
    assert_eq!(UnitRarity::Epic.scale_price(9), 23);
    assert_eq!(UnitRarity::Legendary.scale_price(80), 320);
}

#[test]
fn the_sheet_is_deterministic_and_round_trips_through_json() {
    let mut unit = sheet(UnitRarity::Rare);
    unit.allocated = stats4(1, 2, 0, 0);
    let json = serde_json::to_string(&unit).unwrap();
    let back: UnitStatSheet = serde_json::from_str(&json).unwrap();
    assert_eq!(back, unit);
    assert_eq!(back.totals(30), unit.totals(30));
    assert_eq!(back.unspent_points(30), unit.unspent_points(30));
}

#[test]
fn a_unit_without_the_new_fields_keeps_its_json() {
    let plain = unit(1);
    let json = serde_json::to_value(&plain).unwrap();
    for key in ["rarity", "base_stats", "growth_milli", "allocated"] {
        assert!(json.get(key).is_none(), "{key}");
    }
    let back: Unit = serde_json::from_value(json).unwrap();
    assert!(!back.sheet.is_active());
}

#[test]
fn a_unit_with_a_sheet_flattens_it_and_reads_back() {
    let mut with_sheet = unit(2);
    with_sheet.sheet = sheet(UnitRarity::Epic);
    let json = serde_json::to_value(&with_sheet).unwrap();
    assert_eq!(json["rarity"], "epic");
    assert_eq!(json["base_stats"]["str"], 6);
    assert_eq!(json["growth_milli"]["vit"], 600);
    let back: Unit = serde_json::from_value(json).unwrap();
    assert_eq!(back, with_sheet);
}

#[test]
fn a_sheet_without_a_service_record_reads_as_zero_and_stays_out_of_the_json() {
    let mut with_sheet = unit(2);
    with_sheet.sheet = sheet(UnitRarity::Rare);
    let json = serde_json::to_value(&with_sheet).unwrap();
    // 옛 저장본과 같은 모양: 기록이 비어 있으면 키가 없고, 읽으면 0 이다.
    assert!(json.get("service").is_none());
    let back: Unit = serde_json::from_value(json).unwrap();
    assert_eq!(back.sheet.service, UnitService::default());
}

#[test]
fn the_service_record_round_trips_and_the_lapse_window_is_seven_days() {
    let mut with_sheet = unit(2);
    with_sheet.sheet = sheet(UnitRarity::Rare);
    with_sheet.sheet.service.record_day(10, false);
    with_sheet.sheet.service.record_day(11, true);
    with_sheet.sheet.service.record_win(true);
    with_sheet.sheet.service.add_line_count(5);
    let json = serde_json::to_value(&with_sheet).unwrap();
    assert_eq!(json["service"]["service_days"], 1);
    assert_eq!(json["service"]["last_lapse_day"], 11);
    assert_eq!(json["service"]["boss_fights"], 1);
    let back: Unit = serde_json::from_value(json).unwrap();
    assert_eq!(back, with_sheet);
    let service = back.sheet.service;
    assert!(!service.lapse_free(17, 7));
    assert!(service.lapse_free(18, 7));
}

fn mage_job(tier: u32) -> UnitJobDef {
    UnitJobDef {
        id: format!("magic_{tier}"),
        line: JobLine::Magic,
        tier,
        name: "마법사".into(),
        base: BaseStats::ZERO,
        growth: BaseStats::ZERO,
        timidity: 50,
        promote_to: None,
        min_level: 0,
        min_wins: 0,
        min_service_days: 0,
        line_count: 0,
        needs_boss: false,
        cost: 0,
    }
}

#[test]
fn a_skill_order_allows_only_the_lines_skills_once_and_within_the_slots() {
    let job = mage_job(1);
    assert_eq!(job.default_skill_order(), ["fireball"]);
    assert_eq!(job.validate_skill_order(&[]), Ok(()));
    assert_eq!(job.validate_skill_order(&["fireball".to_owned()]), Ok(()));
    assert_eq!(
        job.validate_skill_order(&["guard".to_owned()]),
        Err(SkillOrderError::NotAllowed("guard".to_owned()))
    );
    let twice = ["fireball".to_owned(), "fireball".to_owned()];
    assert_eq!(
        job.validate_skill_order(&twice),
        Err(SkillOrderError::Duplicate("fireball".to_owned()))
    );
    // 2·3단계는 칸만 늘고 새 스킬은 없다 (콘텐츠 후속).
    assert_eq!(mage_job(3).skill_slots(), 3);
    assert_eq!(mage_job(3).default_skill_order(), ["fireball"]);
}
