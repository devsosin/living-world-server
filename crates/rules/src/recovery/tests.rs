use living_world_domain::ids::LocationId;
use living_world_domain::time::{GameTime, Position};
use living_world_domain::world::static_world;

use super::*;

fn low(hp: u32, max: u32) -> Vitals {
    Vitals {
        hp,
        mp: 22,
        max_hp: max,
        max_mp: 22,
    }
}

#[test]
fn field_rest_takes_low_hp_to_half_in_a_few_real_minutes_at_6x() {
    // 최대 70, 10% = 7. 6배속에서 실제 1분 = 게임 6분.
    let start = low(7, 70);
    let after = vitals_after(start, FIELD_REST_PERMILLE, 16 * 60);
    assert!(after.hp >= 35, "{after:?}");
}

#[test]
fn settlement_rest_fills_everything_in_about_three_real_minutes_at_6x() {
    let start = low(7, 70);
    let seconds = full_seconds(start, SETTLEMENT_REST_PERMILLE).unwrap();
    assert_eq!(
        vitals_after(start, SETTLEMENT_REST_PERMILLE, seconds).hp,
        70
    );
    assert_eq!(
        vitals_after(start, SETTLEMENT_REST_PERMILLE, seconds - 1).hp,
        69
    );
    let real_minutes = seconds / 6 / 60;
    assert!((2..=3).contains(&real_minutes), "{real_minutes}");
}

#[test]
fn the_time_to_fill_does_not_depend_on_level() {
    let a = full_seconds(low(16, 160), FIELD_REST_PERMILLE).unwrap();
    let b = full_seconds(low(7, 70), FIELD_REST_PERMILLE).unwrap();
    assert!(a.abs_diff(b) <= 60);
}

#[test]
fn natural_regeneration_is_slow_and_clamped_to_max() {
    let start = low(35, 70);
    let hour = vitals_after(start, NATURAL_PERMILLE, 3600);
    assert_eq!(hour.hp, 35 + 8);
    assert_eq!(vitals_after(start, NATURAL_PERMILLE, 10_000_000).hp, 70);
    assert_eq!(full_seconds(start, 0), None);
}

#[test]
fn rest_needs_something_to_recover_and_stillness() {
    let map = static_world().unwrap().map;
    let at = |id: &str| Position::AtNode {
        location: LocationId::new(id),
    };
    let now = GameTime(100);
    let hurt = low(10, 70);
    let gate = at("gate");
    assert_eq!(
        can_rest(&map, &gate, Activity::Moving, hurt, &[], now),
        Err(RestError::Moving)
    );
    assert_eq!(
        can_rest(&map, &gate, Activity::Resting, hurt, &[], now),
        Err(RestError::AlreadyResting)
    );
    assert_eq!(
        can_rest(&map, &gate, Activity::Still, low(70, 70), &[], now),
        Err(RestError::AlreadyFull)
    );
    let town = can_rest(&map, &gate, Activity::Still, hurt, &[], now).unwrap();
    assert_eq!(town.place, RestPlace::Settlement);
    let field = can_rest(&map, &at("north_forest"), Activity::Still, hurt, &[], now).unwrap();
    assert_eq!(field.place, RestPlace::Field);
    assert!(field.full_at > town.full_at, "야외가 더 오래 걸린다");
}

#[test]
fn rest_is_offered_for_hurt_units_and_lasts_until_the_slowest_is_full() {
    let map = static_world().unwrap().map;
    let gate = Position::AtNode {
        location: LocationId::new("gate"),
    };
    let now = GameTime(100);
    let full = low(70, 70);
    let monster = unit_vitals(10, 200);
    let alone = can_rest(&map, &gate, Activity::Still, low(60, 70), &[], now).unwrap();
    let with = can_rest(&map, &gate, Activity::Still, low(60, 70), &[monster], now).unwrap();
    assert!(with.full_at > alone.full_at, "가장 늦은 유닛에 맞춘다");
    // 캐릭터가 가득이어도 유닛이 다쳤으면 쉴 수 있다.
    let only_unit = can_rest(&map, &gate, Activity::Still, full, &[monster], now).unwrap();
    assert_eq!(only_unit.full_at, with.full_at);
    let healthy = unit_vitals(200, 200);
    assert_eq!(
        can_rest(&map, &gate, Activity::Still, full, &[healthy], now),
        Err(RestError::AlreadyFull)
    );
}

#[test]
fn unit_hp_recovers_at_the_same_rate_as_the_character() {
    let after = vitals_after(unit_vitals(10, 200), SETTLEMENT_REST_PERMILLE, 60);
    assert_eq!((after.hp, after.mp), (10 + 10, 0));
    let seconds = full_seconds(unit_vitals(10, 200), FIELD_REST_PERMILLE).unwrap();
    assert_eq!(
        vitals_after(unit_vitals(10, 200), FIELD_REST_PERMILLE, seconds).hp,
        200
    );
}
