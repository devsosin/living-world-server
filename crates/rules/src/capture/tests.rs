use living_world_domain::EntityId;
use living_world_domain::attributes::Attributes;
use living_world_domain::ids::MonsterSpeciesId;
use living_world_domain::monster::MonsterSpecies;

use super::*;

fn profile(base_rate: f64, resistance: f64) -> TameProfile {
    TameProfile {
        species: None,
        base_rate,
        resistance,
    }
}

fn species(capturable: bool) -> MonsterSpecies {
    MonsterSpecies {
        id: MonsterSpeciesId::new("wolf"),
        name: "늑대".to_owned(),
        capturable,
        base_capture_rate: 0.2,
        capture_resistance: 0.05,
        stats: Attributes {
            max_hp: 30,
            max_mp: 0,
            attack: 5,
            defense: 1,
            accuracy: 5,
            evasion: 0,
        },
        exp_reward: 10,
        gold_reward: 1,
        growth: None,
        base_stats: None,
        growth_milli: None,
        pack: None,
        speed_percent: None,
        timidity: None,
        skills: Vec::new(),
        leader_skills: Vec::new(),
    }
}

#[test]
fn chance_follows_the_linear_formula() {
    // 0.2 + (1 − 0.5) × 0.5 + 3 × 0.02 − 0.1 = 0.41
    let p = capture_chance(&profile(0.2, 0.1), 0.5, 3);
    assert!((p - 0.41).abs() < 1e-9);
}

#[test]
fn chance_rises_as_hp_falls() {
    let target = profile(0.1, 0.0);
    let chances: Vec<f64> = [1.0, 0.75, 0.5, 0.25, 0.0]
        .iter()
        .map(|&ratio| capture_chance(&target, ratio, 0))
        .collect();
    assert!(chances.windows(2).all(|w| w[0] < w[1]));
}

#[test]
fn chance_rises_with_skill_and_falls_with_resistance() {
    let base = capture_chance(&profile(0.1, 0.1), 0.5, 2);
    assert!(capture_chance(&profile(0.1, 0.1), 0.5, 3) > base);
    assert!(capture_chance(&profile(0.1, 0.2), 0.5, 2) < base);
}

#[test]
fn chance_is_clamped_to_five_and_ninety_five_percent() {
    assert_eq!(capture_chance(&profile(0.0, 5.0), 1.0, 0), 0.05);
    assert_eq!(capture_chance(&profile(1.0, 0.0), 0.0, 50), 0.95);
    assert_eq!(capture_chance(&profile(f64::NAN, 0.0), 0.5, 0), 0.05);
    // 범위 밖 HP 비율은 잘라서 쓴다.
    assert_eq!(
        capture_chance(&profile(0.1, 0.0), 2.0, 0),
        capture_chance(&profile(0.1, 0.0), 1.0, 0)
    );
}

#[test]
fn only_capturable_species_get_a_profile() {
    let wolf = TameProfile::from_species(&species(true)).unwrap();
    assert_eq!(wolf.species, Some(MonsterSpeciesId::new("wolf")));
    assert_eq!((wolf.base_rate, wolf.resistance), (0.2, 0.05));
    assert_eq!(TameProfile::from_species(&species(false)), None);
}

#[test]
fn ledger_issues_each_monster_once() {
    let monster = TamedMonster {
        id: EntityId(9),
        species: None,
        stats: species(true).stats,
        hp: 10,
        tick: 4,
        variant: None,
        tamer: None,
    };
    let mut ledger = TameLedger::default();
    assert!(ledger.claim(&monster));
    assert!(!ledger.claim(&monster));
}

#[test]
fn timidity_shifts_capture_by_two_thousandths_per_point_within_ten_points() {
    use super::timidity_capture_modifier as modifier;
    assert_eq!(modifier(50), 0.0);
    assert!((modifier(80) + 0.06).abs() < 1e-12);
    assert!((modifier(20) - 0.06).abs() < 1e-12);
    assert_eq!(modifier(0), 0.10);
    assert_eq!(modifier(100), -0.10);
}
