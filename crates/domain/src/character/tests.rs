use super::constants::MAX_LEVEL;
use super::*;
use crate::EntityId;
use crate::ids::{LocationId, SkillId};
use crate::item::{Equipment, Inventory, WeaponType};
use crate::quest::QuestLog;
use crate::stats::{StatId, derive};
use crate::time::Position;
use crate::world::static_world;

fn hero(level: u32) -> Character {
    Character {
        id: EntityId(1),
        name: "hero".to_string(),
        job: Job::Adventurer,
        level,
        exp: exp_for_level(level),
        hp: 10,
        mp: 5,
        stats: Job::Adventurer.stats_at(level),
        gold: 0,
        food: 0,
        taming: 0,
        position: Position::AtNode {
            location: LocationId::new("gate"),
        },
        skills: Vec::new(),
        inventory: Inventory::default(),
        skill_progress: Vec::new(),
        learn_counters: Vec::new(),
        weapon_proficiency: Vec::new(),
        discovery_counters: DiscoveryCounters::default(),
        trail_progress: Vec::new(),
        exploration: Default::default(),
        special_offers: Vec::new(),
        dungeon_run: None,
        dungeon_cooldowns: Vec::new(),
        boss_kills: Vec::new(),
        discovered_places: Vec::new(),
        equipment: Equipment::default(),
        starting_weapon_chosen: false,
        allocated: Default::default(),
        trained: Default::default(),
        unspent_points: 0,
        class_base: None,
        completed_events: Vec::new(),
        quests: QuestLog::default(),
        stamina: None,
    }
}

#[test]
fn level_follows_exp_thresholds_and_caps() {
    assert_eq!(level_for_exp(0), 1);
    assert_eq!(level_for_exp(exp_for_level(2) - 1), 1);
    assert_eq!(level_for_exp(exp_for_level(2)), 2);
    assert_eq!(level_for_exp(u64::MAX), MAX_LEVEL);
}

#[test]
fn gaining_exp_levels_up_and_grows_stats_but_unlocks_no_skills() {
    let mut character = hero(2);
    let before = character.stats;
    let gain = character.gain_exp(exp_for_level(3) - character.exp);
    assert_eq!(character.level, 3);
    assert_eq!(gain.levels_gained, 1);
    assert!(character.skills.is_empty() && character.skill_progress.is_empty());
    assert_eq!(
        character.stats.max_hp,
        before.max_hp + 6 /* 체력 성장 0.75×(레벨 2→3 사이 버림 차이 포함) */
    );
    assert_eq!((character.hp, character.mp), (10, 5), "현재 HP/MP 는 유지");
}

#[test]
fn gaining_exp_can_skip_several_levels_at_once() {
    let mut character = hero(1);
    let gain = character.gain_exp(exp_for_level(9));
    assert_eq!((character.level, gain.levels_gained), (9, 8));
    assert_eq!(character.gain_exp(1), ExpGain::default());
}

#[test]
fn losing_exp_never_drops_below_current_level_start() {
    let mut character = hero(4);
    character.exp = exp_for_level(4) + 30;
    character.lose_exp(1_000);
    assert_eq!(character.exp, exp_for_level(4));
    assert_eq!(character.level, 4);
}

#[test]
fn losing_exp_above_the_floor_subtracts_exactly() {
    let mut character = hero(4);
    character.exp = exp_for_level(4) + 30;
    character.lose_exp(10);
    assert_eq!(character.exp, exp_for_level(4) + 20);
}

#[test]
fn mastery_level_follows_the_thresholds() {
    let levels: Vec<u32> = [0, 9, 10, 29, 30, 69, 70, 149, 150, 10_000]
        .iter()
        .map(|&c| level_for_counter(c))
        .collect();
    assert_eq!(levels, [1, 1, 2, 2, 3, 3, 4, 4, 5, 5]);
}

#[test]
fn discovering_a_skill_starts_at_mastery_one_and_is_idempotent() {
    let mut character = hero(1);
    assert!(character.discover_skill(SkillId::new("scouting")));
    assert!(!character.discover_skill(SkillId::new("scouting")));
    assert_eq!(character.mastery_of(&SkillId::new("scouting")), Some(1));
    assert_eq!(character.skills, [SkillId::new("scouting")]);
    assert_eq!(character.mastery_of(&SkillId::new("guard")), None);
}

#[test]
fn migrating_old_skills_marks_them_discovered_and_moves_taming() {
    let mut character = hero(3);
    character.skills = vec![SkillId::new("taming"), SkillId::new("fireball")];
    character.taming = 3;
    character.migrate_skills();
    character.migrate_skills();
    assert_eq!(character.skill_progress.len(), 2);
    assert_eq!(character.mastery_of(&SkillId::new("taming")), Some(3));
    assert_eq!(character.mastery_of(&SkillId::new("fireball")), Some(1));
}

#[test]
fn old_character_json_without_progress_fields_loads_and_new_ones_are_omitted_when_empty() {
    let mut value = serde_json::to_value(hero(1)).unwrap();
    for key in ["skill_progress", "weapon_proficiency", "discovery_counters"] {
        assert!(value.get(key).is_none(), "{key}");
    }
    value.as_object_mut().unwrap().remove("equipment");
    let back: Character = serde_json::from_value(value).unwrap();
    assert!(back.skill_progress.is_empty() && back.weapon_proficiency.is_empty());
}

#[test]
fn skill_and_progress_json_carry_no_discovery_conditions() {
    let skill = Skill {
        id: SkillId::new("guard"),
        name: "방어".into(),
        kind: SkillKind::Passive,
        requirements: vec![StatRequirement {
            stat: StatKind::Defense,
            min: 5,
        }],
        mastery_effects: Vec::new(),
        icon: None,
        tier: SkillTier::Basic,
        learn: None,
        scales_as: None,
    };
    let mut character = hero(1);
    character.discover_skill(SkillId::new("guard"));
    let text = format!(
        "{}{}",
        serde_json::to_string(&skill).unwrap(),
        serde_json::to_string(&character).unwrap()
    );
    for banned in ["discover", "condition", "threshold"] {
        assert!(!text.contains(banned), "{banned}");
    }
}

#[test]
fn every_discovery_skill_exists_in_the_static_catalog() {
    let world = static_world().unwrap();
    for discovery in DISCOVERIES {
        assert!(
            world.skills.iter().any(|s| s.id == discovery.skill_id()),
            "{}",
            discovery.skill
        );
    }
    assert!(world.skills.iter().any(|s| s.id.0 == "haggling"));
    assert!(DISCOVERIES.iter().all(|d| d.skill != "haggling"));
    assert!(world.character.has_skill(&SkillId::new("fireball")));
    assert_eq!(world.character.mastery_of(&SkillId::new("taming")), Some(3));
}

#[test]
fn the_starting_character_cache_matches_the_stat_formulas() {
    let leon = static_world().unwrap().character;
    assert_eq!(leon.stats, leon.base_stats(leon.level));
}

/// 권장 배분(레벨마다 1포인트를 권장 스탯에)을 따른 직업×레벨 능력치 (design/33 "직업 성장" 비교표).
/// 순서: HP/MP/공격/방어/명중/회피. 무기는 직업의 대표 계열이다.
#[test]
fn recommended_allocation_matches_the_design_comparison_table() {
    use crate::item::WeaponType;
    let cases: [(Job, Option<WeaponType>, u32, [u32; 6]); 15] = [
        (Job::Adventurer, None, 1, [68, 21, 8, 4, 5, 3]),
        (Job::Adventurer, None, 10, [158, 75, 26, 15, 14, 12]),
        (Job::Adventurer, None, 20, [266, 135, 46, 28, 24, 22]),
        (
            Job::Warrior,
            Some(WeaponType::Sword),
            1,
            [86, 15, 9, 6, 4, 2],
        ),
        (
            Job::Warrior,
            Some(WeaponType::Sword),
            10,
            [194, 42, 27, 18, 8, 6],
        ),
        (
            Job::Warrior,
            Some(WeaponType::Sword),
            20,
            [314, 72, 47, 31, 13, 11],
        ),
        (Job::Mage, Some(WeaponType::Staff), 1, [56, 36, 8, 2, 5, 3]),
        (
            Job::Mage,
            Some(WeaponType::Staff),
            10,
            [122, 117, 26, 6, 14, 12],
        ),
        (
            Job::Mage,
            Some(WeaponType::Staff),
            20,
            [194, 207, 46, 10, 24, 22],
        ),
        (
            Job::Scout,
            Some(WeaponType::Dagger),
            1,
            [68, 24, 7, 4, 8, 6],
        ),
        (
            Job::Scout,
            Some(WeaponType::Dagger),
            10,
            [146, 69, 25, 14, 26, 24],
        ),
        (
            Job::Scout,
            Some(WeaponType::Dagger),
            20,
            [236, 123, 45, 26, 46, 44],
        ),
        (Job::Ranger, Some(WeaponType::Bow), 1, [68, 21, 8, 4, 8, 6]),
        (
            Job::Ranger,
            Some(WeaponType::Bow),
            10,
            [146, 54, 21, 13, 21, 19],
        ),
        (
            Job::Ranger,
            Some(WeaponType::Bow),
            20,
            [236, 90, 36, 23, 36, 34],
        ),
    ];
    for (job, weapon, level, expected) in cases {
        let table = job.growth();
        let totals = table
            .at_level(level)
            .with_added(table.recommended, level - 1);
        let a = derive(totals, weapon);
        let got = [
            a.max_hp, a.max_mp, a.attack, a.defense, a.accuracy, a.evasion,
        ];
        assert_eq!(got, expected, "{job:?} Lv{level}");
    }
}

#[test]
fn every_playable_job_has_a_growth_table_and_totals_stay_in_range_at_level_999() {
    for job in [
        Job::Adventurer,
        Job::Warrior,
        Job::Mage,
        Job::Scout,
        Job::Ranger,
    ] {
        let table = job.growth();
        let totals = table.at_level(999).with_added(table.recommended, 998);
        let a = derive(totals, None);
        assert!((5_000..20_000).contains(&a.max_hp), "{job:?} {}", a.max_hp);
    }
}

#[test]
fn changing_job_keeps_allocated_and_trained_points() {
    use crate::stats::BaseStats;
    let mut character = hero(5);
    character.allocated = BaseStats {
        strength: 2,
        ..BaseStats::ZERO
    };
    character.trained = BaseStats {
        agility: 1,
        ..BaseStats::ZERO
    };
    let before = character.stat_totals(5);
    character.job = Job::Mage;
    let after = character.stat_totals(5);
    assert_eq!(after.strength - Job::Mage.growth().at_level(5).strength, 2);
    assert_eq!(after.agility - Job::Mage.growth().at_level(5).agility, 1);
    assert_ne!(before, after);
}

#[test]
fn skills_name_the_weapon_family_their_attack_scales_as() {
    let world = static_world().unwrap();
    let family = |id: &str| {
        world
            .skills
            .iter()
            .find(|skill| skill.id.0 == id)
            .and_then(|skill| skill.scales_as)
    };
    assert_eq!(family("fireball"), Some(WeaponType::Staff));
    assert_eq!(family("aimed_shot"), Some(WeaponType::Bow));
    assert_eq!(family("power_strike"), Some(WeaponType::Sword));
}

#[test]
fn the_level_999_curve_matches_the_design_table() {
    let cases = [
        (2, 50),
        (10, 4_110),
        (20, 18_621),
        (50, 129_854),
        (100, 570_908),
        (300, 6_697_624),
        (500, 22_804_341),
        (700, 52_891_058),
        (999, 132_634_532),
    ];
    for (level, start) in cases {
        assert_eq!(exp_for_level(level), start, "Lv{level}");
        assert_eq!(level_for_exp(start), level);
        assert_eq!(level_for_exp(start - 1), level - 1);
    }
    assert_eq!(exp_for_level(999) - exp_for_level(998), 348_501);
    assert_eq!(level_for_exp(u64::MAX), 999);
    assert_eq!(MAX_LEVEL, 999);
}

#[test]
fn each_level_gained_gives_one_point_even_when_several_rise_at_once() {
    let mut character = hero(1);
    let gain = character.gain_exp(exp_for_level(6));
    assert_eq!((gain.levels_gained, gain.points_gained), (5, 5));
    assert_eq!(character.unspent_points, 5);
    let none = character.gain_exp(0);
    assert_eq!(none.points_gained, 0);
    assert_eq!(
        character.unspent_points, 5,
        "같은 경험치로 다시 주지 않는다"
    );
    let mut top = hero(1);
    top.gain_exp(u64::MAX);
    assert_eq!((top.level, top.unspent_points), (999, 998));
}

#[test]
fn allocating_spends_points_raises_the_stat_and_refreshes_the_cache() {
    let mut character = hero(3);
    character.unspent_points = 5;
    let before = character.stats;
    character.allocate_stat(StatId::Vit, 3).unwrap();
    assert_eq!(
        (character.unspent_points, character.allocated.vitality),
        (2, 3)
    );
    assert_eq!(character.stats.max_hp, before.max_hp + 18);
    assert_eq!(character.stats, character.base_stats(3));
    assert_eq!(
        (character.hp, character.mp),
        (10, 5),
        "현재 HP/MP 는 그대로"
    );
}

#[test]
fn allocating_more_than_unspent_or_zero_changes_nothing() {
    let mut character = hero(3);
    character.unspent_points = 2;
    let snapshot = character.clone();
    assert_eq!(
        character.allocate_stat(StatId::Str, 3),
        Err(AllocateError::NoUnspentPoints)
    );
    assert_eq!(
        character.allocate_stat(StatId::Str, 0),
        Err(AllocateError::NoUnspentPoints)
    );
    assert_eq!(character, snapshot);
}

#[test]
fn level_999_attributes_and_exp_fit_their_types() {
    let mut character = hero(999);
    character.unspent_points = 998;
    character.allocate_stat(StatId::Vit, 998).unwrap();
    assert!(character.stats.max_hp < 100_000);
    assert!(exp_for_level(999) < u64::from(u32::MAX));
}
