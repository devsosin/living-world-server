use living_world_domain::EntityId;

use super::fixtures::*;
use crate::battle::*;

/// 아군 플레이어(1)·몬스터(3) 대 적(2). 적은 오래 버티게 HP 를 크게 잡는다.
fn setup_with(skill: Option<Ability>, monster_attack: u32, seed: u64) -> BattleSetup {
    let tough = stats(2000, 20, 40);
    let monster = stats(2000, monster_attack, 40);
    let mut setup = BattleSetup::new(
        BattleId(1),
        seed,
        vec![
            participant(1, Side::Allied, true, tough),
            participant(3, Side::Allied, false, monster),
            participant(2, Side::Hostile, false, tough),
        ],
    );
    if let Some(skill) = skill {
        setup.unit_skills = vec![(EntityId(3), vec![skill])];
    }
    setup
}

fn skill_ticks(ticks: &[TickResult], skill: Ability) -> Vec<u32> {
    ticks
        .iter()
        .filter(|t| {
            t.events.iter().any(|e| {
                matches!(e, BattleEvent::SkillUsed { unit, skill: s, .. } if unit.0 == 3 && *s == skill)
            })
        })
        .map(|t| t.tick)
        .collect()
}

fn attacks_by(ticks: &[TickResult], unit: u64) -> Vec<(u32, bool, u32)> {
    ticks
        .iter()
        .flat_map(|t| {
            t.events.iter().filter_map(move |e| match e {
                BattleEvent::Attacked {
                    attacker,
                    hit,
                    damage,
                    ..
                } if attacker.0 == unit => Some((t.tick, *hit, *damage)),
                _ => None,
            })
        })
        .collect()
}

#[test]
fn no_skill_events_without_unit_skills() {
    let (_, ticks) = run(setup_with(None, 20, 5));
    assert!(skill_ticks(&ticks, Ability::PackHunt).is_empty());
    assert!(skill_ticks(&ticks, Ability::Charge).is_empty());
}

#[test]
fn pack_hunt_fires_when_an_ally_is_next_to_the_target_and_respects_its_cooldown() {
    let (_, ticks) = run(setup_with(Some(Ability::PackHunt), 20, 5));
    let used = skill_ticks(&ticks, Ability::PackHunt);
    assert!(used.len() >= 2, "{used:?}");
    for pair in used.windows(2) {
        assert!(pair[1] - pair[0] >= 50, "{used:?}");
    }
    // 스킬이 나간 틱의 늑대 공격은 ×1.4: (20 × 1.4 − 방어 2) = 26, 보통은 18. 맞았다면 26 이다.
    let boosted: Vec<_> = attacks_by(&ticks, 3)
        .into_iter()
        .filter(|(tick, hit, _)| *hit && used.contains(tick))
        .collect();
    assert!(!boosted.is_empty());
    assert!(boosted.iter().all(|(_, _, damage)| *damage == 26));
    let plain: Vec<_> = attacks_by(&ticks, 3)
        .into_iter()
        .filter(|(tick, hit, _)| *hit && !used.contains(tick))
        .collect();
    assert!(plain.iter().all(|(_, _, damage)| *damage == 18));
}

#[test]
fn pack_hunt_needs_another_ally_beside_the_target() {
    // (필드 48x32: 도주 구역 밖 구석에 둔다) 플레이어 없이 몬스터만 가까이 있는 경우는 만들 수 없으므로(플레이어 필수) 플레이어를 멀리 둔다.
    let mut state = start_battle(setup_with(Some(Ability::PackHunt), 20, 5)).unwrap();
    let corner = Vec2::new(6.0, 4.0);
    state.units[0].position = corner;
    state.units[0].move_target = Some(corner);
    let first = (0..40).find_map(|_| {
        let tick = step(&mut state, &[]).unwrap();
        let attacked = tick
            .events
            .iter()
            .any(|e| matches!(e, BattleEvent::Attacked { attacker, .. } if attacker.0 == 3));
        attacked.then_some(tick)
    });
    let first = first.expect("늑대가 공격한다");
    assert!(!first.events.iter().any(|e| matches!(
        e,
        BattleEvent::SkillUsed {
            skill: Ability::PackHunt,
            ..
        }
    )));
}

#[test]
fn charge_runs_at_double_speed_inside_range_four_and_boosts_the_first_hit_once_per_cooldown() {
    let (_, ticks) = run(setup_with(Some(Ability::Charge), 30, 5));
    let used = skill_ticks(&ticks, Ability::Charge);
    assert!(!used.is_empty());
    for pair in used.windows(2) {
        assert!(pair[1] - pair[0] >= 75, "{used:?}");
    }
    // 돌진 직후의 첫 공격은 (30 × 1.5 − 2) = 43, 그 밖은 28 (명중했을 때).
    let attacks = attacks_by(&ticks, 3);
    let first_after = attacks.iter().find(|(tick, _, _)| *tick > used[0]).unwrap();
    assert!(if first_after.1 {
        first_after.2 == 43
    } else {
        first_after.2 == 0
    });
    assert!(
        attacks
            .iter()
            .filter(|(_, hit, _)| *hit)
            .all(|(_, _, d)| *d == 43 || *d == 28)
    );
}

#[test]
fn skills_are_deterministic_for_the_same_seed_and_input() {
    for skill in [Ability::PackHunt, Ability::Charge] {
        let (_, a) = run(setup_with(Some(skill), 25, 11));
        let (_, b) = run(setup_with(Some(skill), 25, 11));
        let events = |ticks: &[TickResult]| -> Vec<_> {
            ticks.iter().map(|t| (t.tick, t.events.clone())).collect()
        };
        assert_eq!(events(&a), events(&b));
    }
}

#[test]
fn a_fleeing_monster_uses_no_skill_and_players_cannot_cast_unit_skills() {
    let mut setup = setup_with(Some(Ability::Charge), 30, 5);
    setup
        .unit_skills
        .push((EntityId(3), vec![Ability::Charge, Ability::PackHunt]));
    let mut state = start_battle(setup).unwrap();
    state.units[1].fleeing = true;
    let (_, ticks) = run_state(state);
    assert!(skill_ticks(&ticks, Ability::Charge).is_empty());
    assert!(skill_ticks(&ticks, Ability::PackHunt).is_empty());
    assert_eq!(Ability::parse_skill("charge"), None);
    assert_eq!(Ability::parse_skill("pack_hunt"), None);
    assert_eq!(Ability::parse_unit_skill("charge"), Some(Ability::Charge));
}
