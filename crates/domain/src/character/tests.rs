use super::constants::{ADVENTURER_GROWTH_PER_LEVEL, MAX_LEVEL};
use super::*;
use crate::EntityId;
use crate::ids::{LocationId, SkillId};
use crate::item::{Equipment, Inventory};
use crate::time::Position;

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
        equipment: Equipment::default(),
        stamina: None,
    }
}

fn catalog() -> Vec<Skill> {
    vec![
        Skill {
            id: SkillId::new("fireball"),
            name: "화염구".to_string(),
            kind: SkillKind::Active { mp_cost: 12 },
            unlock_level: 3,
        },
        Skill {
            id: SkillId::new("later"),
            name: "후반 스킬".to_string(),
            kind: SkillKind::Passive,
            unlock_level: 8,
        },
    ]
}

#[test]
fn level_follows_exp_thresholds_and_caps() {
    assert_eq!(level_for_exp(0), 1);
    assert_eq!(level_for_exp(exp_for_level(2) - 1), 1);
    assert_eq!(level_for_exp(exp_for_level(2)), 2);
    assert_eq!(level_for_exp(u64::MAX), MAX_LEVEL);
}

#[test]
fn gaining_exp_levels_up_grows_stats_and_unlocks_skills() {
    let mut character = hero(2);
    let before = character.stats;
    let gain = character.gain_exp(exp_for_level(3) - character.exp, &catalog());
    assert_eq!(character.level, 3);
    assert_eq!(gain.levels_gained, 1);
    assert_eq!(gain.unlocked_skills, [SkillId::new("fireball")]);
    assert_eq!(
        character.stats.max_hp,
        before.max_hp + ADVENTURER_GROWTH_PER_LEVEL.max_hp
    );
    assert_eq!((character.hp, character.mp), (10, 5), "현재 HP/MP 는 유지");
}

#[test]
fn gaining_exp_can_skip_several_levels_and_unlock_once() {
    let mut character = hero(1);
    let gain = character.gain_exp(exp_for_level(9), &catalog());
    assert_eq!((character.level, gain.levels_gained), (9, 8));
    assert_eq!(character.skills.len(), 2);
    let again = character.gain_exp(1, &catalog());
    assert_eq!(again, ExpGain::default());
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
