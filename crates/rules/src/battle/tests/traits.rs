//! 개체 특성의 전투 효과 (D-045 B, SRV-115): 치명타·고유 스킬 위력과 재사용 대기·결정론·특성 없는 개체의 불변.

use living_world_domain::EntityId;

use super::fixtures::*;
use crate::battle::*;
use crate::variant::TraitEffects;

/// 늑대(3)에게 효과를 주고 같은 상황으로 싸운다 (`unit_skills` 와 같은 구성).
fn setup_with(effects: TraitEffects, skill: Option<Ability>, seed: u64) -> BattleSetup {
    let tough = stats(2000, 20, 40);
    let mut setup = BattleSetup::new(
        BattleId(1),
        seed,
        vec![
            participant(1, Side::Allied, true, tough),
            participant(3, Side::Allied, false, tough),
            participant(2, Side::Hostile, false, tough),
        ],
    );
    if let Some(skill) = skill {
        setup.unit_skills = vec![(EntityId(3), vec![skill])];
    }
    if !effects.is_empty() {
        setup.unit_traits = vec![(EntityId(3), effects)];
    }
    setup
}

fn hits_by(ticks: &[TickResult], unit: u64) -> Vec<(u32, u32, bool)> {
    ticks
        .iter()
        .flat_map(|t| {
            t.events.iter().filter_map(move |e| match e {
                BattleEvent::Attacked {
                    attacker,
                    hit: true,
                    damage,
                    critical,
                    ..
                } if attacker.0 == unit => Some((t.tick, *damage, *critical)),
                _ => None,
            })
        })
        .collect()
}

#[test]
fn no_traits_means_no_crit_roll_and_the_same_frames_as_before() {
    let plain = run(setup_with(TraitEffects::default(), None, 9)).1;
    assert!(
        plain
            .iter()
            .flat_map(|t| &t.events)
            .all(|e| !matches!(e, BattleEvent::Attacked { critical: true, .. }))
    );
    // 같은 시드·같은 입력이면 프레임이 같다.
    let again = run(setup_with(TraitEffects::default(), None, 9)).1;
    assert_eq!(plain, again);
    // 다른 유닛에게만 효과를 주면 나머지 유닛의 난수 흐름이 달라지지 않는다 (명중 판정 순서가 그대로).
    let other = TraitEffects {
        crit_points: 0,
        speed_percent: 0,
        ..TraitEffects::default()
    };
    assert_eq!(plain, run(setup_with(other, None, 9)).1);
}

#[test]
fn a_crit_chance_trait_crits_for_one_and_a_half_times_and_only_for_its_owner() {
    let effects = TraitEffects {
        crit_points: 100,
        ..TraitEffects::default()
    };
    let (_, ticks) = run(setup_with(effects, None, 9));
    let wolf = hits_by(&ticks, 3);
    assert!(!wolf.is_empty());
    // 공격 20 − 방어 0 = 20 (회피 0 인 단순 구성): 치명타는 30.
    assert!(wolf.iter().all(|(_, _, critical)| *critical));
    let plain_damage = hits_by(&ticks, 1)[0].1;
    assert!(
        wolf.iter()
            .all(|(_, damage, _)| *damage == plain_damage * 3 / 2)
    );
    assert!(hits_by(&ticks, 1).iter().all(|(_, _, critical)| !*critical));
}

#[test]
fn a_partial_crit_chance_lands_near_its_rate() {
    let effects = TraitEffects {
        crit_points: 30,
        ..TraitEffects::default()
    };
    let (mut crits, mut hits) = (0u32, 0u32);
    for seed in 0..40 {
        let (_, ticks) = run(setup_with(effects, None, seed));
        for (_, _, critical) in hits_by(&ticks, 3) {
            hits += 1;
            crits += u32::from(critical);
        }
    }
    let rate = f64::from(crits) / f64::from(hits);
    assert!((rate - 0.30).abs() < 0.06, "{crits}/{hits}");
}

#[test]
fn pack_hunt_power_is_raised_only_when_the_skill_is_unlocked() {
    let effects = TraitEffects {
        pack_hunt_power: 40,
        ..TraitEffects::default()
    };
    let strong = |skill: Option<Ability>| -> Vec<u32> {
        let (_, ticks) = run(setup_with(effects, skill, 5));
        hits_by(&ticks, 3).into_iter().map(|(_, d, _)| d).collect()
    };
    let locked = strong(None);
    assert!(locked.iter().all(|d| *d == locked[0]));
    let unlocked = strong(Some(Ability::PackHunt));
    // 무리 사냥 ×1.4 에 +40%p → ×1.8: 공격 20 → 36, 방어 2 를 빼 34.
    assert!(unlocked.contains(&34), "{unlocked:?}");
    assert!(unlocked.iter().all(|d| *d == 34 || *d == locked[0]));
}

#[test]
fn charge_power_and_cooldown_cut_apply_to_the_charge_skill() {
    let effects = TraitEffects {
        charge_power: 30,
        charge_cooldown_cut: 20,
        ..TraitEffects::default()
    };
    let used = |effects: TraitEffects| -> Vec<u32> {
        let (_, ticks) = run(setup_with(effects, Some(Ability::Charge), 5));
        ticks
            .iter()
            .filter(|t| {
                t.events.iter().any(|e| {
                    matches!(e, BattleEvent::SkillUsed { unit, skill: Ability::Charge, .. } if unit.0 == 3)
                })
            })
            .map(|t| t.tick)
            .collect()
    };
    let base = used(TraitEffects::default());
    let cut = used(effects);
    assert!(!base.is_empty() && !cut.is_empty());
    // 쿨다운 75틱 → 60틱.
    if base.len() >= 2 {
        assert!(base[1] - base[0] >= 75);
    }
    if cut.len() >= 2 {
        assert!(cut[1] - cut[0] >= 60 && cut[1] - cut[0] < 75, "{cut:?}");
    }
}

#[test]
fn trait_effects_scale_speed_and_gold_with_integer_rounding_down() {
    let effects = TraitEffects {
        speed_percent: 15,
        drop_gold_percent: 45,
        ..TraitEffects::default()
    };
    assert_eq!(effects.speed(120), 138);
    assert_eq!(effects.speed(100), 115);
    assert_eq!(effects.gold(15), 21);
    assert_eq!(TraitEffects::default().gold(15), 15);
}
