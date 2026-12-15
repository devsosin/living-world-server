use living_world_domain::EntityId;
use living_world_domain::ids::MonsterSpeciesId;
use living_world_domain::monster::SpeciesGrowth;
use living_world_domain::stats::Stats;
use living_world_domain::unit::{Unit, UnitGrowth, UnitKind, UnitStatus};
use living_world_domain::world::StaticWorld;

use super::*;

const STATIC_WORLD: &str = include_str!("../../../domain/data/static_world.json");

fn species_growth(id: &str) -> SpeciesGrowth {
    let world: StaticWorld = serde_json::from_str(STATIC_WORLD).unwrap();
    world
        .species
        .into_iter()
        .find(|s| s.id.0 == id)
        .and_then(|s| s.growth)
        .unwrap()
}

fn tamed(growth: &SpeciesGrowth) -> Unit {
    Unit {
        id: EntityId(9),
        name: "늑대".into(),
        kind: UnitKind::CapturedMonster {
            species: MonsterSpeciesId::new("wolf"),
        },
        stats: growth.base,
        hp: growth.base.max_hp,
        status: UnitStatus::Ready,
        growth: UnitGrowth::fresh(),
    }
}

fn stats(max_hp: u32, attack: u32, defense: u32, accuracy: u32, evasion: u32) -> Stats {
    Stats {
        max_hp,
        max_mp: 0,
        attack,
        defense,
        accuracy,
        evasion,
    }
}

#[test]
fn level_ten_stats_match_the_design_table() {
    assert_eq!(
        species_growth("wolf").stats_at(10),
        stats(94, 19, 7, 10, 12)
    );
    assert_eq!(
        species_growth("forest_boar").stats_at(10),
        stats(127, 19, 12, 6, 3)
    );
}

#[test]
fn level_one_is_the_base_and_stats_never_decrease() {
    for id in ["wolf", "forest_boar"] {
        let growth = species_growth(id);
        assert_eq!(growth.stats_at(1), growth.base);
        assert_eq!(growth.stats_at(0), growth.base);
        for level in 1..10 {
            let (a, b) = (growth.stats_at(level), growth.stats_at(level + 1));
            assert!(b.max_hp >= a.max_hp && b.attack >= a.attack && b.defense >= a.defense);
            assert!(b.accuracy >= a.accuracy && b.evasion >= a.evasion);
        }
    }
}

#[test]
fn every_capturable_species_has_growth_data() {
    let world: StaticWorld = serde_json::from_str(STATIC_WORLD).unwrap();
    for species in world.species.iter().filter(|s| s.capturable) {
        assert!(species.growth.is_some(), "{} 성장표가 없다", species.id.0);
    }
}

#[test]
fn share_is_half_rounded_down() {
    assert_eq!(monster_xp_share(30), 15);
    assert_eq!(monster_xp_share(35), 17);
    assert_eq!(monster_xp_share(1), 0);
}

#[test]
fn only_survivors_of_a_won_battle_are_eligible() {
    assert!(is_xp_eligible(true, 1));
    assert!(!is_xp_eligible(true, 0));
    assert!(!is_xp_eligible(false, 10));
}

#[test]
fn grant_below_a_threshold_adds_xp_only() {
    let growth = species_growth("wolf");
    let mut unit = tamed(&growth);
    let gain = grant_xp(&mut unit, &growth, 20, 5);
    assert_eq!((gain.received, gain.capped, gain.level_to), (20, false, 1));
    assert_eq!(gain.new_stats, None);
    assert_eq!(unit.growth.xp, Some(20));
}

#[test]
fn level_up_grows_stats_and_hp_by_the_max_hp_gain_only() {
    let growth = species_growth("wolf");
    let mut unit = tamed(&growth);
    unit.hp = 30;
    let gain = grant_xp(&mut unit, &growth, 50, 5);
    assert_eq!((gain.level_from, gain.level_to), (1, 2));
    assert_eq!(unit.stats, growth.stats_at(2));
    // 최대 HP 가 3 늘었으니 현재 HP 도 3 늘고 전부 회복되지는 않는다.
    assert_eq!(unit.hp, 30 + growth.stats_at(2).max_hp - growth.base.max_hp);
    assert!(unit.hp < unit.stats.max_hp);
}

#[test]
fn several_levels_can_rise_at_once() {
    let growth = species_growth("forest_boar");
    let mut unit = tamed(&growth);
    let gain = grant_xp(&mut unit, &growth, 450, 10);
    assert_eq!((gain.level_from, gain.level_to), (1, 4));
    assert_eq!(unit.stats, growth.stats_at(4));
}

#[test]
fn xp_beyond_the_player_level_cap_is_lost() {
    let growth = species_growth("wolf");
    let mut unit = tamed(&growth);
    let gain = grant_xp(&mut unit, &growth, 1000, 2);
    assert_eq!((gain.level_to, gain.xp), (2, 199));
    assert!(gain.capped);
    assert_eq!(gain.received, 199);
    let again = grant_xp(&mut unit, &growth, 40, 2);
    assert_eq!(
        (again.received, again.capped, again.new_stats),
        (0, true, None)
    );
    // 플레이어 레벨이 오르면 다시 쌓인다.
    let raised = grant_xp(&mut unit, &growth, 1, 3);
    assert_eq!((raised.received, raised.level_to), (1, 3));
}

#[test]
fn max_level_stops_at_its_start_value() {
    let growth = species_growth("wolf");
    let mut unit = tamed(&growth);
    grant_xp(&mut unit, &growth, 100_000, 10);
    assert_eq!((unit.growth.level, unit.growth.xp), (Some(10), Some(4050)));
    assert_eq!(unit.stats, growth.stats_at(10));
    assert_eq!(level_cap(0), 1);
    assert_eq!(level_cap(99), 10);
}

#[test]
fn the_same_input_gives_the_same_result() {
    let growth = species_growth("wolf");
    let (mut a, mut b) = (tamed(&growth), tamed(&growth));
    assert_eq!(
        grant_xp(&mut a, &growth, 333, 6),
        grant_xp(&mut b, &growth, 333, 6)
    );
    assert_eq!(a, b);
}

#[test]
fn the_species_skill_unlocks_at_level_three_once() {
    let growth = species_growth("wolf");
    let mut unit = tamed(&growth);
    let gain = grant_xp(&mut unit, &growth, 50, 10);
    assert_eq!((gain.level_to, gain.new_skills.is_empty()), (2, true));
    let gain = grant_xp(&mut unit, &growth, 150, 10);
    assert_eq!(gain.level_to, 3);
    assert_eq!(gain.new_skills, vec!["pack_hunt".to_owned()]);
    assert_eq!(unit.growth.skills, vec!["pack_hunt".to_owned()]);
    let gain = grant_xp(&mut unit, &growth, 500, 10);
    assert!(gain.level_to > 3 && gain.new_skills.is_empty());
    assert_eq!(unit.growth.skills.len(), 1);
}

#[test]
fn every_capturable_species_skill_is_in_the_table_and_parses_to_an_ability() {
    use crate::battle::Ability;
    use living_world_domain::unit::UNIT_SKILLS;
    let world: StaticWorld = serde_json::from_str(STATIC_WORLD).unwrap();
    for species in world.species.iter().filter(|s| s.capturable) {
        let skill = UNIT_SKILLS.iter().find(|s| s.species == species.id.0);
        assert!(skill.is_some(), "{} 고유 스킬이 없다", species.id.0);
        assert!(Ability::parse_unit_skill(skill.unwrap().id).is_some());
    }
}
