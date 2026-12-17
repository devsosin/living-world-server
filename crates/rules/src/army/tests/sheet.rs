use living_world_domain::EntityId;
use living_world_domain::attributes::AttributeId;
use living_world_domain::monster::{Rarity, StatRolls, Variant};
use living_world_domain::stats::{BaseStats, StatId};
use living_world_domain::unit::{
    Army, JobLine, MercenaryPreset, Unit, UnitAllocateError, UnitJobDef, UnitRarity, UnitStatus,
};

use super::fixtures::*;
use crate::army::{
    Hire, RecruitError, allocate_unit_stat, recruit, recruit_rarity, refresh_sheet_stats,
    tamed_rarity, unit_from_tamed,
};
use crate::growth::grant_xp;

fn stats4(strength: u32, vitality: u32, agility: u32, intellect: u32) -> BaseStats {
    BaseStats {
        strength,
        vitality,
        agility,
        intellect,
    }
}

fn preset(with_sheet: bool) -> MercenaryPreset {
    MercenaryPreset {
        id: "shield_soldier".into(),
        name: "방패병".into(),
        stats: stats(80),
        wage: 8,
        signing_fee: 60,
        required_level: 1,
        job: with_sheet.then(|| "test_shield_1".to_owned()),
    }
}

/// 시험용 직업 표: 방패 라인 1단계 하나 (기본 5/12/2/0, 성장 400/800/200/0).
fn jobs() -> Vec<UnitJobDef> {
    vec![UnitJobDef {
        id: "test_shield_1".into(),
        line: JobLine::Shield,
        tier: 1,
        name: "시험 방패병".into(),
        base: stats4(5, 12, 2, 0),
        growth: stats4(400, 800, 200, 0),
        promote_to: None,
        min_level: 0,
        cost: 0,
    }]
}

fn hire(unit_id: u64, slot: usize) -> Hire {
    Hire {
        unit_id: EntityId(unit_id),
        hired_at: 0,
        world_seed: 42,
        slot,
    }
}

/// 희귀도가 `want` 인 유닛 ID 를 찾는다 (결정론이라 늘 같은 ID 가 나온다).
fn id_with(want: UnitRarity) -> u64 {
    (1..10_000)
        .find(|id| recruit_rarity(42, *id, "shield_soldier", 0) == want)
        .unwrap()
}

#[test]
fn recruit_rarity_is_deterministic_and_follows_the_odds() {
    assert_eq!(
        recruit_rarity(7, 9, "raider", 1),
        recruit_rarity(7, 9, "raider", 1)
    );
    let total = 20_000u64;
    let mut counts = [0u64; 4];
    for key in 0..total {
        let rarity = recruit_rarity(7, key, "raider", 0);
        counts[UnitRarity::ALL.iter().position(|r| *r == rarity).unwrap()] += 1;
    }
    // 75 / 20 / 4.5 / 0.5 % (허용 오차 ±1.5%p, 전설은 0.2~0.9%).
    let percent = |index: usize| counts[index] as f64 * 100.0 / total as f64;
    assert!((percent(0) - 75.0).abs() < 1.5, "{counts:?}");
    assert!((percent(1) - 20.0).abs() < 1.5, "{counts:?}");
    assert!((percent(2) - 4.5).abs() < 1.5, "{counts:?}");
    assert!((0.2..0.9).contains(&percent(3)), "{counts:?}");
}

#[test]
fn the_slot_and_preset_change_the_roll() {
    let rolls: Vec<UnitRarity> = (0..400)
        .map(|key| recruit_rarity(1, key, "scout", 2))
        .collect();
    let other_slot: Vec<UnitRarity> = (0..400)
        .map(|key| recruit_rarity(1, key, "scout", 3))
        .collect();
    assert_ne!(rolls, other_slot);
}

#[test]
fn a_hired_mercenary_gets_the_sheet_scaled_price_and_a_derived_start() {
    for want in UnitRarity::ALL {
        let id = id_with(want);
        let hired = recruit(
            &Army::empty(),
            5,
            10_000,
            &preset(true),
            &jobs(),
            hire(id, 0),
        )
        .unwrap();
        let unit = hired.unit;
        assert_eq!(unit.sheet.rarity, Some(want));
        assert_eq!(hired.gold, 10_000 - want.scale_price(60));
        assert_eq!(unit.upkeep.wage, Some(want.scale_price(8)));
        assert_eq!((unit.growth.level, unit.growth.xp), (Some(1), Some(0)));
        // 레벨 1 능력치 = derive(기본 스탯): 힘 5 체력 12 민첩 2 지능 0.
        assert_eq!(unit.stats.max_hp, 20 + 6 * 12);
        assert_eq!(unit.stats.attack, 7);
        assert_eq!(unit.stats.defense, 5);
        assert_eq!(unit.hp, unit.stats.max_hp);
        assert_eq!(unit.status, UnitStatus::Ready);
    }
}

#[test]
fn the_scaled_fee_is_what_the_gold_check_uses() {
    let id = id_with(UnitRarity::Legendary);
    let result = recruit(&Army::empty(), 5, 100, &preset(true), &jobs(), hire(id, 0));
    assert_eq!(
        result.unwrap_err(),
        RecruitError::NotEnoughGold {
            need: 240,
            have: 100
        }
    );
}

#[test]
fn a_preset_without_a_sheet_keeps_the_old_path() {
    let hired = recruit(&Army::empty(), 5, 1000, &preset(false), &jobs(), hire(3, 0)).unwrap();
    assert!(!hired.unit.sheet.is_active());
    assert_eq!(hired.unit.stats, stats(80));
    assert_eq!(hired.unit.growth.level, None);
    assert_eq!(hired.gold, 940);
    assert_eq!(hired.unit.upkeep.wage, Some(8));
}

#[test]
fn xp_level_up_recomputes_the_sheet_and_raises_hp_by_the_gain() {
    let id = id_with(UnitRarity::Common);
    let mut unit = recruit(&Army::empty(), 5, 1000, &preset(true), &jobs(), hire(id, 0))
        .unwrap()
        .unit;
    unit.hp = 50;
    let before = unit.stats;
    let gain = grant_xp(&mut unit, None, &[], 450, 10);
    assert!(gain.level_to > gain.level_from);
    let after = gain.new_stats.expect("레벨이 올랐다");
    assert_eq!(unit.stats, after);
    assert_eq!(after, unit.sheet.derived(gain.level_to).unwrap());
    assert!(after.max_hp > before.max_hp);
    assert_eq!(unit.hp, 50 + (after.max_hp - before.max_hp));
    // 미배분 포인트는 계산이라 레벨과 함께 는다 (일반 0.5/레벨).
    assert_eq!(
        unit.sheet.unspent_points(gain.level_to),
        (gain.level_to - 1) / 2
    );
}

#[test]
fn allocating_updates_the_cache_and_reports_the_changes() {
    let id = id_with(UnitRarity::Legendary);
    let mut unit = recruit(
        &Army::empty(),
        5,
        10_000,
        &preset(true),
        &jobs(),
        hire(id, 0),
    )
    .unwrap()
    .unit;
    assert_eq!(
        allocate_unit_stat(&mut unit, StatId::Vit, &[]),
        Err(UnitAllocateError::NoUnspentPoints)
    );
    grant_xp(&mut unit, None, &[], 450, 10);
    let level = unit.growth.level_or_default();
    let unspent = unit.sheet.unspent_points(level);
    assert!(unspent > 0);
    let hp = unit.hp;
    let max_hp = unit.stats.max_hp;
    let changes = allocate_unit_stat(&mut unit, StatId::Vit, &[]).unwrap();
    let hp_change = changes.iter().find(|c| c.id == AttributeId::MaxHp).unwrap();
    assert_eq!((hp_change.before, hp_change.after), (max_hp, max_hp + 6));
    assert_eq!(unit.hp, hp);
    assert_eq!(unit.sheet.unspent_points(level), unspent - 1);
    assert_eq!(unit.stats, unit.sheet.derived(level).unwrap());
}

#[test]
fn a_legacy_unit_cannot_allocate() {
    let mut legacy = unit(1);
    assert_eq!(
        allocate_unit_stat(&mut legacy, StatId::Str, &[]),
        Err(UnitAllocateError::NoStatSystem)
    );
    assert_eq!(refresh_sheet_stats(&mut legacy, &[]), None);
}

#[test]
fn a_captured_monster_gets_the_species_sheet_and_the_variant_grade() {
    let mut species = wolf();
    species.base_stats = Some(stats4(7, 3, 6, 0));
    species.growth_milli = Some(stats4(800, 600, 600, 0));
    let plain = unit_from_tamed(&tamed(1, 30), Some(&species), &[]);
    assert_eq!(plain.sheet.rarity, Some(UnitRarity::Common));
    assert_eq!(plain.stats.attack, 9);
    assert_eq!(plain.stats.max_hp, 38);
    assert_eq!(plain.hp, 30);
    for (grade, rarity) in [
        (Rarity::Uncommon, UnitRarity::Rare),
        (Rarity::Rare, UnitRarity::Epic),
        (Rarity::Legendary, UnitRarity::Legendary),
    ] {
        let variant = Variant {
            rarity: Some(grade),
            ..Variant::default()
        };
        assert_eq!(tamed_rarity(Some(&variant)), rarity);
    }
    assert_eq!(tamed_rarity(None), UnitRarity::Common);
}

#[test]
fn the_variant_is_applied_on_top_of_the_derived_attributes() {
    let mut species = wolf();
    species.base_stats = Some(stats4(10, 10, 10, 0));
    species.growth_milli = Some(BaseStats::ZERO);
    let mut monster = tamed(1, 30);
    monster.variant = Some(Variant {
        stat_rolls: Some(StatRolls {
            max_hp: 8,
            attack: -8,
            defense: 0,
            accuracy: 0,
            evasion: 0,
        }),
        ..Variant::default()
    });
    let unit = unit_from_tamed(&monster, Some(&species), &[]);
    // derive(10,10,10,0): 최대 HP 80, 공격 12 → HP +8% = 86, 공격 −8% = 11.
    assert_eq!((unit.stats.max_hp, unit.stats.attack), (86, 11));
}

#[test]
fn a_species_without_a_sheet_keeps_the_old_stats() {
    let unit = unit_from_tamed(&tamed(1, 30), Some(&wolf()), &[]);
    assert!(!unit.sheet.is_active());
    assert_eq!(unit.stats, stats(30));
}

#[test]
fn the_sheet_survives_a_json_round_trip_with_the_same_values() {
    let id = id_with(UnitRarity::Epic);
    let mut unit = recruit(
        &Army::empty(),
        5,
        10_000,
        &preset(true),
        &jobs(),
        hire(id, 0),
    )
    .unwrap()
    .unit;
    grant_xp(&mut unit, None, &[], 2000, 20);
    allocate_unit_stat(&mut unit, StatId::Str, &[]).unwrap();
    let json = serde_json::to_string(&unit).unwrap();
    let back: Unit = serde_json::from_str(&json).unwrap();
    assert_eq!(back, unit);
    let level = back.growth.level_or_default();
    assert_eq!(
        back.sheet.unspent_points(level),
        unit.sheet.unspent_points(level)
    );
    assert_eq!(back.sheet.derived(level), Some(back.stats));
}

#[test]
fn the_seed_tables_approximate_the_old_attributes() {
    use living_world_domain::attributes::Attributes;
    use living_world_domain::stats::derive;
    use living_world_domain::unit::unit_job;
    use living_world_domain::world::static_world;
    // 최대 HP·공격은 15% 안, 나머지는 ±3 안 (명중 = 2+민첩, 방어 = (힘+체력)÷3 같은 식 구조 때문에 완전히 같을 수 없다).
    let close = |name: &str, old: Attributes, new: Attributes| {
        let near = |a: u32, b: u32| a.abs_diff(b) * 100 <= a.max(b) * 15;
        assert!(near(old.max_hp, new.max_hp), "{name} hp {old:?} {new:?}");
        assert!(near(old.attack, new.attack), "{name} atk {old:?} {new:?}");
        for (a, b) in [
            (old.defense, new.defense),
            (old.accuracy, new.accuracy),
            (old.evasion, new.evasion),
        ] {
            assert!(a.abs_diff(b) <= 3, "{name} {old:?} {new:?}");
        }
    };
    let world = static_world().unwrap();
    for species in world.species.iter().filter(|s| s.capturable) {
        let (base, growth) = (species.base_stats.unwrap(), species.growth_milli.unwrap());
        for level in [1, 10] {
            let derived = derive(base.grown_milli(growth, level - 1), None);
            close(&species.id.0, species.stats_at(level), derived);
        }
    }
    for preset in world.taverns.iter().flat_map(|tavern| &tavern.candidates) {
        let job = unit_job(&world.unit_jobs, preset.job.as_deref().unwrap()).unwrap();
        let derived = derive(job.base, None);
        close(&preset.id, preset.stats, derived);
    }
}
