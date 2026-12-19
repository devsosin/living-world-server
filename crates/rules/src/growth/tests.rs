use living_world_domain::EntityId;
use living_world_domain::attributes::Attributes;
use living_world_domain::ids::MonsterSpeciesId;
use living_world_domain::monster::MonsterSpecies;
use living_world_domain::unit::{Unit, UnitGrowth, UnitKind, UnitStatus};
use living_world_domain::world::static_world;

use super::*;

fn species(id: &str) -> MonsterSpecies {
    let world = static_world().unwrap();
    world.species.into_iter().find(|s| s.id.0 == id).unwrap()
}

fn tamed(species: &MonsterSpecies) -> Unit {
    Unit {
        id: EntityId(9),
        name: "늑대".into(),
        kind: UnitKind::CapturedMonster {
            species: MonsterSpeciesId::new("wolf"),
        },
        stats: species.stats,
        hp: species.stats.max_hp,
        status: UnitStatus::Ready,
        growth: UnitGrowth::fresh(),
        upkeep: Default::default(),
        sheet: Default::default(),
    }
}

fn stats(max_hp: u32, attack: u32, defense: u32, accuracy: u32, evasion: u32) -> Attributes {
    Attributes {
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
    assert_eq!(species("wolf").stats_at(10), stats(74, 16, 5, 11, 11));
    assert_eq!(species("forest_boar").stats_at(10), stats(102, 18, 9, 7, 3));
}

#[test]
fn level_one_is_the_base_and_stats_never_decrease() {
    for id in ["wolf", "forest_boar"] {
        let sp = species(id);
        assert_eq!(sp.stats_at(1), sp.stats);
        assert_eq!(sp.stats_at(0), sp.stats);
        for level in 1..10 {
            let (a, b) = (sp.stats_at(level), sp.stats_at(level + 1));
            assert!(b.max_hp >= a.max_hp && b.attack >= a.attack && b.defense >= a.defense);
            assert!(b.accuracy >= a.accuracy && b.evasion >= a.evasion);
        }
    }
}

#[test]
fn every_capturable_species_has_growth_data() {
    let world = static_world().unwrap();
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
    let sp = species("wolf");
    let mut unit = tamed(&sp);
    let gain = grant_xp(&mut unit, Some(&sp), &[], 20, 5);
    assert_eq!((gain.received, gain.capped, gain.level_to), (20, false, 1));
    assert_eq!(gain.new_stats, None);
    assert_eq!(unit.growth.xp, Some(20));
}

#[test]
fn level_up_grows_stats_and_hp_by_the_max_hp_gain_only() {
    let sp = species("wolf");
    let mut unit = tamed(&sp);
    unit.hp = 30;
    let gain = grant_xp(&mut unit, Some(&sp), &[], 50, 5);
    assert_eq!((gain.level_from, gain.level_to), (1, 2));
    assert_eq!(unit.stats, sp.stats_at(2));
    // 최대 HP 가 3 늘었으니 현재 HP 도 3 늘고 전부 회복되지는 않는다.
    assert_eq!(unit.hp, 30 + sp.stats_at(2).max_hp - sp.stats.max_hp);
    assert!(unit.hp < unit.stats.max_hp);
}

#[test]
fn several_levels_can_rise_at_once() {
    let sp = species("forest_boar");
    let mut unit = tamed(&sp);
    let gain = grant_xp(&mut unit, Some(&sp), &[], 452, 10);
    assert_eq!((gain.level_from, gain.level_to), (1, 4));
    assert_eq!(unit.stats, sp.stats_at(4));
}

#[test]
fn xp_beyond_the_player_level_cap_is_lost() {
    let sp = species("wolf");
    let mut unit = tamed(&sp);
    let gain = grant_xp(&mut unit, Some(&sp), &[], 1000, 2);
    assert_eq!((gain.level_to, gain.xp), (2, 199));
    assert!(gain.capped);
    assert_eq!(gain.received, 199);
    let again = grant_xp(&mut unit, Some(&sp), &[], 40, 2);
    assert_eq!(
        (again.received, again.capped, again.new_stats),
        (0, true, None)
    );
    // 플레이어 레벨이 오르면 다시 쌓인다.
    let raised = grant_xp(&mut unit, Some(&sp), &[], 1, 3);
    assert_eq!((raised.received, raised.level_to), (1, 3));
}

#[test]
fn max_level_stops_at_its_start_value() {
    let sp = species("wolf");
    let mut unit = tamed(&sp);
    // 플레이어 레벨 10 이 상한이면 레벨 11 시작 직전에서 멈춘다.
    grant_xp(&mut unit, Some(&sp), &[], 100_000, 10);
    assert_eq!((unit.growth.level, unit.growth.xp), (Some(10), Some(4999)));
    assert_eq!(
        xp_ceiling(999),
        855_934_924,
        "최고 레벨은 그 레벨의 시작 값"
    );
    assert_eq!(unit.stats, sp.stats_at(10));
    assert_eq!(level_cap(0), 1);
    assert_eq!(level_cap(99), 99);
    assert_eq!(level_cap(5_000), 999);
}

#[test]
fn the_same_input_gives_the_same_result() {
    let sp = species("wolf");
    let (mut a, mut b) = (tamed(&sp), tamed(&sp));
    assert_eq!(
        grant_xp(&mut a, Some(&sp), &[], 333, 6),
        grant_xp(&mut b, Some(&sp), &[], 333, 6)
    );
    assert_eq!(a, b);
}

#[test]
fn the_species_skill_unlocks_at_level_three_once() {
    let sp = species("wolf");
    let mut unit = tamed(&sp);
    let gain = grant_xp(&mut unit, Some(&sp), &[], 50, 10);
    assert_eq!((gain.level_to, gain.new_skills.is_empty()), (2, true));
    let gain = grant_xp(&mut unit, Some(&sp), &[], 150, 10);
    assert_eq!(gain.level_to, 3);
    assert_eq!(gain.new_skills, vec!["pack_hunt".to_owned()]);
    assert_eq!(unit.growth.skills, vec!["pack_hunt".to_owned()]);
    let gain = grant_xp(&mut unit, Some(&sp), &[], 500, 10);
    assert!(gain.level_to > 3 && gain.new_skills.is_empty());
    assert_eq!(unit.growth.skills.len(), 1);
}

#[test]
fn every_capturable_species_skill_is_in_the_table_and_parses_to_an_ability() {
    use crate::battle::Ability;
    use living_world_domain::unit::UNIT_SKILLS;
    let world = static_world().unwrap();
    for species in world.species.iter().filter(|s| s.capturable) {
        let skill = UNIT_SKILLS.iter().find(|s| s.species == species.id.0);
        assert!(skill.is_some(), "{} 고유 스킬이 없다", species.id.0);
        assert!(Ability::parse_unit_skill(skill.unwrap().id).is_some());
    }
}

#[test]
fn a_freshly_tamed_monster_has_the_wild_species_stats() {
    use crate::army::unit_from_tamed;
    use crate::capture::TamedMonster;
    for id in ["wolf", "forest_boar"] {
        let sp = species(id);
        let tamed = TamedMonster {
            id: EntityId(5),
            species: Some(sp.id.clone()),
            stats: stats(1, 1, 1, 1, 1),
            hp: sp.stats.max_hp,
            tick: 0,
            variant: None,
            tamer: None,
        };
        let unit = unit_from_tamed(&tamed, Some(&sp), &[]);
        // 스탯 시트가 있는 종은 시트에서 식으로 나온 값이고, 야생 값에 가깝다 (표는 `army/tests/sheet.rs` 가 비교한다).
        assert_eq!(Some(unit.stats), unit.sheet.derived(1), "{id}");
        assert!(
            unit.stats.max_hp.abs_diff(sp.stats.max_hp) * 10 <= sp.stats.max_hp,
            "{id}"
        );
        assert!(unit.stats.attack.abs_diff(sp.stats.attack) <= 1, "{id}");
        assert_eq!(sp.stats_at(1), sp.stats, "{id}");
    }
}

#[test]
fn xp_split_divides_the_total_by_the_sharers() {
    assert_eq!(xp_split(240, 12), 20);
    assert_eq!(xp_split(30, 1), 30);
    assert_eq!(xp_split(30, 0), 30);
    assert_eq!(xp_split(35, 2), 17);
}

#[test]
fn xp_split_keeps_a_minimum_of_one_when_there_is_experience() {
    assert_eq!(xp_split(5, 12), 1);
    assert_eq!(xp_split(0, 12), 0);
}

#[test]
fn the_party_multiplier_rises_with_size_up_to_the_cap() {
    let curve: Vec<u64> = (1..=14).map(party_xp_percent).collect();
    assert_eq!(&curve[..3], &[50, 62, 75]);
    assert_eq!(curve[4], 100);
    assert_eq!(curve[8], 150);
    assert!(curve.windows(2).all(|pair| pair[0] <= pair[1]));
    assert_eq!(*curve.last().unwrap(), 150);
    assert_eq!(party_xp_percent(0), 50);
}

#[test]
fn a_party_share_is_the_multiplied_total_split_evenly() {
    // 혼자: 총량의 절반. 부대 8마리(n=9): 총량 ×150% ÷ 9.
    assert_eq!(party_xp_share(60, 1), 30);
    assert_eq!(party_xp_share(270, 9), 45);
    assert_eq!(party_xp_share(1, 1), 1);
    assert_eq!(party_xp_share(0, 9), 0);
}

#[test]
fn the_boss_pool_is_scaled_by_the_kill_count_and_never_recovers() {
    assert_eq!(boss_kill_percent(0), 150);
    assert_eq!(boss_kill_percent(1), 50);
    assert_eq!(boss_kill_percent(2), 25);
    assert_eq!(boss_kill_percent(40), 25);
    assert_eq!(boss_share(300, 0, 0).pool, 450);
    assert_eq!(boss_share(300, 1, 0).pool, 150);
    assert_eq!(boss_share(300, 2, 0).pool, 75);
}

#[test]
fn the_player_takes_the_whole_pool_alone_and_half_with_tamed_monsters() {
    // 혼자라면 450 전부.
    assert_eq!(
        boss_share(300, 0, 0),
        BossShare {
            pool: 450,
            player: 450,
            each_monster: 0
        }
    );
    // design/05 예: 포획 4마리면 플레이어 225, 각 56.
    let party = boss_share(300, 0, 4);
    assert_eq!((party.player, party.each_monster), (225, 56));
    // 2번째 처치(150): 플레이어 75, 각 19.
    let second = boss_share(300, 1, 4);
    assert_eq!((second.player, second.each_monster), (75, 18));
}

#[test]
fn the_boss_split_never_exceeds_the_pool() {
    for base in [0, 1, 7, 300, 1400] {
        for kills in 0..4 {
            for monsters in 0..9 {
                let share = boss_share(base, kills, monsters);
                assert!(
                    share.player + share.each_monster * monsters <= share.pool,
                    "{base} {kills} {monsters}: {share:?}"
                );
            }
        }
    }
}
