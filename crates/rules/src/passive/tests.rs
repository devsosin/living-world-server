use living_world_domain::character::{Character, PassiveKind, WeaponProficiency};
use living_world_domain::item::WeaponType;
use living_world_domain::time::GameTime;
use living_world_domain::world::static_world;

use super::*;

fn hero() -> Character {
    static_world().unwrap().character
}

fn with_weapon(character: &mut Character, weapon: WeaponType, counter: u32) {
    character.weapon_proficiency.push(WeaponProficiency {
        weapon_type: weapon,
        counter,
    });
}

#[test]
fn weapon_mastery_effect_is_unchanged_three_percent_per_level() {
    let mut character = hero();
    assert_eq!(
        passive_bonus(&character, Some(WeaponType::Sword)).attack_percent,
        0,
        "숙련 항목이 없으면 보정 없음"
    );
    with_weapon(&mut character, WeaponType::Sword, 0);
    assert_eq!(
        passive_bonus(&character, Some(WeaponType::Sword)).attack_percent,
        3
    );
    character.weapon_proficiency[0].counter = 150;
    let bonus = passive_bonus(&character, Some(WeaponType::Sword));
    assert_eq!((bonus.attack_percent, bonus.accuracy_percent), (15, 15));
    assert_eq!(passive_bonus(&character, None).attack_percent, 0);
}

#[test]
fn recording_weapon_hits_reports_each_level_once() {
    let mut character = hero();
    assert_eq!(record_weapon_hits(&mut character, WeaponType::Bow, 9), None);
    assert_eq!(
        record_weapon_hits(&mut character, WeaponType::Bow, 1),
        Some(2)
    );
    assert_eq!(record_weapon_hits(&mut character, WeaponType::Bow, 1), None);
}

#[test]
fn walking_raises_the_level_and_the_stamina_effect() {
    let mut character = hero();
    // 600 게임 분 = 36,000초를 걸으면 2 단계.
    let (up, counted) = record_walk(&mut character, GameTime(36_000), 36_000, 0);
    assert_eq!(counted, 36_000);
    assert_eq!(
        up,
        Some(PassiveUp {
            id: "walking",
            level: 2
        })
    );
    let effects = passive_effects(&character, None);
    assert_eq!(
        (
            effects.stamina_max_flat,
            effects.run_drain_reduction_percent
        ),
        (4, 4)
    );
}

#[test]
fn back_and_forth_walking_is_limited_by_the_daily_cap() {
    let mut character = hero();
    for trip in 0..200 {
        record_walk(&mut character, GameTime(1_000 + trip), 3_600, 0);
    }
    assert_eq!(character.passives.walking_minutes(), 720);
    // 다음 게임 날은 다시 반영된다.
    record_walk(&mut character, GameTime(100_000), 3_600, 0);
    assert_eq!(character.passives.walking_minutes(), 780);
}

#[test]
fn standing_still_and_taking_hits_is_limited_per_battle() {
    let mut character = hero();
    assert_eq!(record_hits_taken(&mut character, 25), None);
    assert_eq!(
        record_hits_taken(&mut character, 400),
        Some(PassiveUp {
            id: "toughness",
            level: 2
        })
    );
    assert_eq!(character.passives.toughness_hits, 55);
}

#[test]
fn toughness_adds_hp_percent_and_defense_steps() {
    let mut character = hero();
    character.passives.toughness_hits = 600;
    let effects = passive_effects(&character, None);
    assert_eq!(effects.max_hp_percent, 8);
    assert_eq!(effects.defense_flat, 2);
}

#[test]
fn weapon_side_effects() {
    let mut character = hero();
    with_weapon(&mut character, WeaponType::Staff, 150);
    with_weapon(&mut character, WeaponType::Dagger, 150);
    with_weapon(&mut character, WeaponType::Bow, 150);
    with_weapon(&mut character, WeaponType::Sword, 70);
    let at = |weapon| passive_effects(&character, Some(weapon));
    assert_eq!(at(WeaponType::Staff).max_mp_percent, 12);
    assert_eq!(at(WeaponType::Dagger).crit_basis_points, 400);
    assert_eq!(at(WeaponType::Bow).bow_range_quarters, 4);
    assert_eq!(at(WeaponType::Sword).defense_flat, 1);
}

#[test]
fn combined_effects_never_pass_the_caps() {
    let mut character = hero();
    character.passives.toughness_hits = 10_000;
    character.passives.walking_seconds = 10_000_000;
    with_weapon(&mut character, WeaponType::Sword, 10_000);
    let effects = passive_effects(&character, Some(WeaponType::Sword));
    // 맷집 방어 2 + 검 방어 2 = 4 이지만 상한 3.
    assert_eq!(effects.defense_flat, DEFENSE_FLAT_CAP);
    assert!(effects.max_hp_percent <= MAX_HP_PERCENT_CAP);
    assert!(effects.attack_percent <= ATTACK_ACCURACY_PERCENT_CAP);
}

#[test]
fn crit_is_capped_at_45_percent_with_the_passive_part() {
    use living_world_domain::stats::{MAX_CRIT_BASIS_POINTS, crit_basis_points};
    assert_eq!(capped_crit_basis_points(3_000, 400), 3_400);
    assert_eq!(capped_crit_basis_points(4_300, 400), MAX_CRIT_BASIS_POINTS);
    // 식 값이 점근(40%)에 닿는 극단 민첩에서도 단련 +4%p 를 더해 45% 를 넘지 않는다.
    assert_eq!(
        capped_crit_basis_points(crit_basis_points(u32::MAX), 9_999),
        MAX_CRIT_BASIS_POINTS.min(crit_basis_points(u32::MAX) + 400)
    );
    assert!(capped_crit_basis_points(MAX_CRIT_BASIS_POINTS, 400) <= MAX_CRIT_BASIS_POINTS);
}

#[test]
fn progress_lists_every_enabled_row_with_exact_values() {
    let mut character = hero();
    character.passives.toughness_hits = 40;
    let rows = passive_progress(&character);
    let ids: Vec<_> = rows.iter().map(|row| row.id).collect();
    assert_eq!(
        ids,
        [
            "walking",
            "toughness",
            "weapon_sword",
            "weapon_staff",
            "weapon_dagger",
            "weapon_bow"
        ]
    );
    let toughness = rows.iter().find(|row| row.id == "toughness").unwrap();
    assert_eq!(
        (toughness.level, toughness.progress, toughness.next_at),
        (2, 40, Some(120))
    );
    assert_eq!(character.passives.level(PassiveKind::Toughness), 2);
}
