//! 통솔 갱신·효과·단계 규칙 시험 (D-162 수치).

use living_world_domain::character::Leadership;

use super::*;

fn digest() -> BattleDigest {
    BattleDigest {
        damage_dealt: 900,
        damage_taken: 100,
        units: 4,
        downed: 0,
        result: BattleResult::Victory,
        enemy_level: 10,
        player_level: 10,
        ticks: 40,
        enemy_key: 7,
        day: 1,
    }
}

fn at(value: f64) -> Leadership {
    Leadership {
        value,
        day: 1,
        ..Leadership::default()
    }
}

#[test]
fn a_clean_win_pulls_the_value_up_by_alpha_times_the_gap() {
    let mut state = at(0.0);
    apply_battle(&mut state, &digest());
    // r 0.9 → s_r 1, 손실 0, 승리: p 1.0 → T 100, w 1 → Δ 2.0 → 한 전투 한계 1.5.
    assert!((state.value - 1.5).abs() < 1e-9);
    let mut state = at(90.0);
    apply_battle(&mut state, &digest());
    assert!((state.value - 90.2).abs() < 1e-9, "{}", state.value);
}

#[test]
fn a_loss_pulls_the_value_down_but_one_battle_is_limited() {
    let mut state = at(80.0);
    let lost = BattleDigest {
        damage_dealt: 100,
        damage_taken: 900,
        downed: 4,
        result: BattleResult::Defeat,
        ..digest()
    };
    apply_battle(&mut state, &lost);
    assert!((state.value - 78.5).abs() < 1e-9, "{}", state.value);
}

#[test]
fn losing_to_a_much_higher_level_foe_halves_the_drop() {
    let lost = |foe| BattleDigest {
        damage_dealt: 100,
        damage_taken: 900,
        downed: 4,
        result: BattleResult::Defeat,
        enemy_level: foe,
        ..digest()
    };
    let (mut hard, mut even) = (at(10.0), at(10.0));
    apply_battle(&mut hard, &lost(10));
    apply_battle(&mut even, &lost(13));
    // 같은 레벨은 w 1(Δ −0.2), 3레벨 위는 w 1.15 × 절반.
    assert!(10.0 - even.value < 10.0 - hard.value);
    assert!((10.0 - even.value - 0.2 * 1.15 / 2.0).abs() < 1e-9);
}

#[test]
fn the_daily_cap_stops_each_direction_and_a_new_day_resets_it() {
    let mut state = at(0.0);
    for key in 0..30 {
        apply_battle(
            &mut state,
            &BattleDigest {
                enemy_key: key,
                ..digest()
            },
        );
    }
    assert!((state.value - 10.0).abs() < 1e-9, "{}", state.value);
    apply_battle(&mut state, &BattleDigest { day: 2, ..digest() });
    assert!(state.value > 10.0);
    let mut down = at(50.0);
    let lost = BattleDigest {
        damage_dealt: 0,
        damage_taken: 900,
        downed: 4,
        result: BattleResult::Defeat,
        ..digest()
    };
    for i in 0..30 {
        apply_battle(
            &mut down,
            &BattleDigest {
                enemy_key: i,
                ..lost
            },
        );
    }
    assert!((down.value - 40.0).abs() < 1e-9, "{}", down.value);
}

#[test]
fn repeating_the_same_fight_and_short_fights_weigh_less() {
    let mut fresh = at(0.0);
    let mut stale = at(0.0);
    stale.recent = vec![7; 10];
    let weak = BattleDigest {
        damage_dealt: 600,
        damage_taken: 400,
        ..digest()
    };
    apply_battle(&mut fresh, &weak);
    apply_battle(&mut stale, &weak);
    assert!(stale.value < fresh.value);
    let mut quick = at(0.0);
    apply_battle(&mut quick, &BattleDigest { ticks: 5, ..weak });
    assert!(quick.value < fresh.value / 3.0);
    // 기억하는 키는 30개까지다.
    let mut state = at(0.0);
    for i in 0..40 {
        apply_battle(
            &mut state,
            &BattleDigest {
                enemy_key: i,
                ..weak
            },
        );
    }
    assert_eq!(state.recent.len(), 30);
    assert_eq!(state.recent[0], 10);
}

#[test]
fn one_unit_and_a_weak_foe_are_slow_ways() {
    let mut one = at(0.0);
    let mut many = at(0.0);
    let weak = BattleDigest {
        damage_dealt: 600,
        damage_taken: 400,
        ..digest()
    };
    apply_battle(&mut one, &BattleDigest { units: 1, ..weak });
    apply_battle(&mut many, &weak);
    assert!((many.value / one.value - 4.0).abs() < 1e-9);
    assert!((level_factor(-9) - 0.1).abs() < 1e-12);
    assert_eq!(level_factor(0), 1.0);
    assert_eq!(level_factor(100), 1.5);
}

#[test]
fn no_units_means_no_change_and_the_value_stays_in_range() {
    let mut state = at(40.0);
    assert!(
        apply_battle(
            &mut state,
            &BattleDigest {
                units: 0,
                ..digest()
            }
        )
        .is_none()
    );
    assert_eq!(state.value, 40.0);
    let mut top = at(100.0);
    apply_battle(&mut top, &digest());
    assert!(top.value <= 100.0);
}

#[test]
fn the_tier_changes_only_two_past_the_boundary() {
    assert_eq!(tier_of(19.9), 0);
    assert_eq!(tier_of(20.0), 1);
    assert_eq!(tier_of(100.0), 4);
    assert_eq!(next_tier(0, 21.9), 0);
    assert_eq!(next_tier(0, 22.0), 1);
    assert_eq!(next_tier(1, 19.0), 1, "경계 아래로 한 번 걸쳐도 그대로");
    assert_eq!(next_tier(1, 18.0), 0);
    assert_eq!(next_tier(4, 85.0), 4);
    let mut state = at(21.0);
    state.value = 21.0;
    let changed = (0..60)
        .filter_map(|i| {
            let d = BattleDigest {
                enemy_key: i,
                ..digest()
            };
            apply_battle(&mut state, &d)
        })
        .count();
    assert!(changed <= 1);
}

#[test]
fn effects_follow_the_kind_and_scale_with_lambda_and_s() {
    assert_eq!(led_scale(100.0, 12, 12), 1.0);
    assert!((led_scale(50.0, 6, 12) - 0.25).abs() < 1e-12);
    assert_eq!(led_scale(100.0, 24, 12), 1.0, "상한 넘는 유닛은 s = 1");
    assert_eq!(led_scale(100.0, 3, 0), 0.0);
    assert_eq!(power_bonus_permille(CommandKind::Hired, 1.0), 60);
    assert_eq!(power_bonus_permille(CommandKind::Tamed, 1.0), 120);
    assert_eq!(power_bonus_permille(CommandKind::Summoned, 1.0), 150);
    assert_eq!(power_bonus_permille(CommandKind::Tamed, 0.0), 0);
    assert_eq!(apply_power(100, 150), 115);
    assert_eq!(apply_power(100, 400), 115, "합산 상한 1.15");
    assert_eq!(apply_power(7, 120), 7, "내림");
    assert_eq!(upkeep_gain(CommandKind::Hired, 5, 1.0), 7);
    assert_eq!(upkeep_gain(CommandKind::Tamed, 5, 1.0), 5);
    assert_eq!(defeat_morale_loss(CommandKind::Hired, 10, 1.0), 7);
    assert_eq!(defeat_morale_loss(CommandKind::Hired, 10, 0.0), 10);
    assert!((flee_scale(CommandKind::Hired, 1.0) - 0.7).abs() < 1e-12);
    assert!((flee_scale(CommandKind::Tamed, 1.0) - 0.5).abs() < 1e-12);
    assert!((flee_scale(CommandKind::Tamed, 0.0) - 1.3).abs() < 1e-12);
    assert!((bond_gain_percent(CommandKind::Tamed, 1.0) - 1.2).abs() < 1e-12);
    assert_eq!(bond_gain_percent(CommandKind::Hired, 1.0), 1.0);
    assert_eq!([0.1, 0.2, 0.6, 0.9].map(summon_cap_bonus), [0, 1, 2, 3]);
}
