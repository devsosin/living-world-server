use living_world_domain::EntityId;

use super::fixtures::*;
use crate::battle::*;

fn setup(skills: Vec<Ability>, hostile_hp: u32, seed: u64) -> BattleSetup {
    let mut hostile = stats(hostile_hp, 12, 40);
    hostile.max_mp = 0;
    let mut setup = BattleSetup::new(
        BattleId(1),
        seed,
        vec![
            participant(1, Side::Allied, true, stats(600, 14, 40)),
            participant(2, Side::Hostile, false, hostile),
        ],
    );
    setup.unit_skills = vec![(EntityId(2), skills)];
    setup
}

fn used(ticks: &[TickResult], skill: Ability) -> Vec<u32> {
    ticks
        .iter()
        .filter(|t| {
            t.events.iter().any(|e| {
                matches!(e, BattleEvent::SkillUsed { unit, skill: s, .. } if unit.0 == 2 && *s == skill)
            })
        })
        .map(|t| t.tick)
        .collect()
}

fn foe(state: &BattleState) -> &Combatant {
    state.units.iter().find(|u| u.id.0 == 2).unwrap()
}

#[test]
fn an_enemy_without_skills_never_casts() {
    let (state, ticks) = run(setup(vec![], 300, 3));
    assert!(used(&ticks, Ability::PowerStrike).is_empty());
    assert_eq!(foe(&state).counters.used(Ability::PowerStrike), 0);
}

#[test]
fn power_strike_is_used_in_melee_on_cooldown_and_is_counted() {
    let (state, ticks) = run(setup(vec![Ability::PowerStrike], 2000, 3));
    let at = used(&ticks, Ability::PowerStrike);
    assert!(at.len() >= 2, "{at:?}");
    // 재사용 대기(30틱) 안에는 다시 쓰지 않는다.
    assert!(at.windows(2).all(|w| w[1] - w[0] >= 30), "{at:?}");
    assert_eq!(
        foe(&state).counters.used(Ability::PowerStrike) as usize,
        at.len()
    );
}

#[test]
fn guard_is_used_only_below_half_hp_in_melee() {
    let (state, ticks) = run(setup(vec![Ability::Guard], 200, 7));
    let at = used(&ticks, Ability::Guard);
    assert!(!at.is_empty());
    assert_eq!(foe(&state).counters.used(Ability::Guard), at.len() as u32);
    // 방패 방어는 자기 행동 직전에 HP 가 절반 미만일 때만 쓴다 (최대 200 → 100 미만). 그 틱 프레임이 이미 절반 아래다.
    let first = ticks.iter().find(|t| t.tick == at[0]).unwrap();
    let hp = first.units.iter().find(|u| u.id.0 == 2).unwrap().hp;
    assert!(hp < 100, "{hp}");
}

#[test]
fn skills_do_not_use_mp_and_the_battle_stays_deterministic() {
    let first = run(setup(vec![Ability::PowerStrike, Ability::Guard], 400, 11));
    let second = run(setup(vec![Ability::PowerStrike, Ability::Guard], 400, 11));
    assert_eq!(first.0.units, second.0.units);
    assert_eq!(foe(&first.0).mp, 0);
}
