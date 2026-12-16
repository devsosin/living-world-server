use super::constants::{ADVENTURER_GROWTH_PER_LEVEL, MAX_LEVEL};
use super::*;
use crate::EntityId;
use crate::ids::{LocationId, SkillId};
use crate::item::{Equipment, Inventory};
use crate::quest::QuestLog;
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
        before.max_hp + ADVENTURER_GROWTH_PER_LEVEL.max_hp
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
