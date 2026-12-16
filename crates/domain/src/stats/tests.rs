use super::*;
use crate::item::WeaponType;

fn stats(strength: u32, vitality: u32, agility: u32, intellect: u32) -> BaseStats {
    BaseStats {
        strength,
        vitality,
        agility,
        intellect,
    }
}

#[test]
fn wire_names_are_str_vit_agi_int() {
    let json = serde_json::to_string(&stats(1, 2, 3, 4)).unwrap();
    assert_eq!(json, r#"{"str":1,"vit":2,"agi":3,"int":4}"#);
    assert!(
        serde_json::from_str::<BaseStats>(r#"{"str":1,"vit":2,"agi":3,"int":4,"sense":1}"#)
            .is_err()
    );
    assert_eq!(serde_json::to_string(&StatId::Agi).unwrap(), r#""agi""#);
}

#[test]
fn growth_is_floored_per_thousand_over_total_levels() {
    let grown = stats(6, 8, 3, 5).grown_milli(stats(2000, 750, 1000, 2000), 3);
    assert_eq!(grown, stats(12, 10, 6, 11), "0.75×3=2.25 → 2");
    assert_eq!(
        stats(1, 1, 1, 1).grown_milli(stats(500, 500, 500, 500), 1),
        stats(1, 1, 1, 1)
    );
}

#[test]
fn the_six_attributes_follow_the_design_formulas() {
    let s = stats(7, 11, 2, 3);
    let a = derive(s, Some(WeaponType::Sword));
    assert_eq!(
        (
            a.max_hp, a.max_mp, a.attack, a.defense, a.accuracy, a.evasion
        ),
        (86, 15, 9, 6, 4, 2)
    );
    assert_eq!(derive(s, None).attack, 9, "맨손 = 힘");
    let mixed = stats(4, 8, 6, 6);
    assert_eq!(derive(mixed, Some(WeaponType::Dagger)).attack, 7);
    assert_eq!(derive(mixed, Some(WeaponType::Bow)).attack, 7);
    assert_eq!(
        derive(stats(1, 6, 3, 10), Some(WeaponType::Staff)).attack,
        8,
        "10×2÷3=6"
    );
}

#[test]
fn crit_follows_the_diminishing_curve_with_a_hard_cap() {
    let pct = |agi| f64::from(crit_basis_points(agi)) / 100.0;
    assert_eq!(crit_basis_points(6), 0);
    assert_eq!(crit_basis_points(0), 0);
    assert!((pct(24) - 9.2).abs() < 0.1);
    assert!((pct(50) - 16.9).abs() < 0.1);
    assert!((pct(100) - 24.4).abs() < 0.1);
    assert!((pct(300) - 33.2).abs() < 0.1);
    assert!((pct(999) - 37.7).abs() < 0.1);
    assert!(crit_basis_points(u32::MAX) <= MAX_CRIT_BASIS_POINTS);
}

#[test]
fn move_and_attack_speed_do_not_saturate_early() {
    assert_eq!(
        [10, 24, 50, 999].map(move_speed_percent),
        [107, 112, 116, 124]
    );
    assert_eq!(
        [2, 10, 24, 50, 100, 300, 999].map(attack_speed_agi_part),
        [0, 4, 7, 11, 14, 17, 19]
    );
    assert_eq!(attack_speed_percent(2, 8), 108);
    assert_eq!(attack_speed_percent(24, 12), 119);
    assert_eq!(attack_speed_percent(300, 12), 125, "공유 상한");
    assert_eq!(attack_speed_percent(1000, 12), 125);
}

#[test]
fn stamina_for_the_adventurer_stays_one_hundred() {
    assert_eq!(stamina_max(8), 100);
}

#[test]
fn level_999_values_do_not_overflow() {
    let big = stats(2_003, 2_007, 501, 1_001);
    let a = derive(big, Some(WeaponType::Sword));
    assert_eq!(a.max_hp, 12_062);
    assert_eq!(a.attack, 2_005);
    assert_eq!(a.defense, 1_336);
    assert_eq!((a.accuracy, a.evasion), (503, 501));
    let huge = stats(u32::MAX, u32::MAX, u32::MAX, u32::MAX);
    let _ = derive(huge, Some(WeaponType::Staff));
}
