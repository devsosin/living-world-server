//! 일반 공격 사거리 (D-901~D-903, 규칙 24, #450): 사거리 값, 사거리에서의 공격, 거리 유지, 옛 기록 재생.
//! 전후 수치: `cargo test -p living-world-rules range -- --ignored --nocapture`.

use living_world_domain::EntityId;
use living_world_domain::item::WeaponType;
use living_world_domain::unit::{JobLine, Tactic};

use super::fixtures::*;
use crate::battle::constants::{
    BOW_ATTACK_RANGE, MELEE_RANGE, RANGE_RULE_VERSION, STAFF_ATTACK_RANGE,
};
use crate::battle::*;

const PLAYER: EntityId = EntityId(1);
const FOE: EntityId = EntityId(2);

/// 두 유닛 전투의 결과 묶음.
#[derive(Default)]
struct Row {
    wins: u64,
    defeats: u64,
    other: u64,
    ticks: u64,
    hp_left: f64,
}

fn duel_setup(range: f64, version: u32, seed: u64) -> BattleSetup {
    let mut setup = BattleSetup::new(
        BattleId(1),
        seed,
        duel(stats(120, 12, 10), stats(120, 12, 10)),
    );
    setup.config.rule_version = version;
    for p in &mut setup.participants {
        p.tactic = Tactic::Attack;
    }
    if range > MELEE_RANGE {
        setup.unit_ranges.push((PLAYER, range));
    }
    setup
}

/// 3대3: 아군 셋 모두 같은 사거리, 적 셋은 근접.
fn group_setup(range: f64, version: u32, seed: u64) -> BattleSetup {
    let hero = stats(120, 12, 10);
    let mut participants = vec![participant(1, Side::Allied, true, hero)];
    participants.extend((3..=4).map(|id| participant(id, Side::Allied, false, hero)));
    participants.extend(
        (2..=2)
            .chain(5..=6)
            .map(|id| participant(id, Side::Hostile, false, hero)),
    );
    let mut setup = BattleSetup::new(BattleId(1), seed, participants);
    setup.config.rule_version = version;
    for p in &mut setup.participants {
        p.tactic = Tactic::Attack;
    }
    if range > MELEE_RANGE {
        setup.unit_ranges.extend(
            (1..=4)
                .filter(|id| *id != 2)
                .map(|id| (EntityId(id), range)),
        );
    }
    setup
}

fn distance(state: &BattleState) -> f64 {
    let at = |id| state.units.iter().find(|u| u.id == id).unwrap().position;
    at(PLAYER).distance(at(FOE))
}

/// 첫 일반 공격이 나간 틱의 두 유닛 사이 거리 (공격자가 `attacker`).
fn first_attack_distance(setup: BattleSetup, attacker: EntityId) -> f64 {
    let mut state = start_battle(setup).unwrap();
    while !state.is_finished() {
        let result = step(&mut state, &[]).unwrap();
        let attacked = result
            .events
            .iter()
            .any(|e| matches!(e, BattleEvent::Attacked { attacker: a, .. } if *a == attacker));
        if attacked {
            return distance(&state);
        }
    }
    panic!("공격이 나가지 않았다");
}

#[test]
fn weapon_family_ranges_and_the_item_range_override() {
    use crate::battle::weapon_attack_range as range;
    assert_eq!(range(Some(WeaponType::Sword), None), MELEE_RANGE);
    assert_eq!(range(Some(WeaponType::Dagger), None), MELEE_RANGE);
    assert_eq!(range(Some(WeaponType::Staff), None), STAFF_ATTACK_RANGE);
    assert_eq!(range(Some(WeaponType::Bow), None), BOW_ATTACK_RANGE);
    assert_eq!(range(None, None), MELEE_RANGE);
    // 아이템 값이 계열 기본값보다 우선한다. 무의미한 값은 무시한다.
    assert_eq!(range(Some(WeaponType::Bow), Some(7.0)), 7.0);
    assert_eq!(range(Some(WeaponType::Sword), Some(2.0)), 2.0);
    assert_eq!(range(Some(WeaponType::Bow), Some(-1.0)), BOW_ATTACK_RANGE);
    assert_eq!(
        range(Some(WeaponType::Bow), Some(f64::NAN)),
        BOW_ATTACK_RANGE
    );
}

#[test]
fn job_line_ranges_follow_the_matching_weapon() {
    use crate::battle::line_attack_range as range;
    assert_eq!(range(JobLine::Sword), MELEE_RANGE);
    assert_eq!(range(JobLine::Shield), MELEE_RANGE);
    assert_eq!(range(JobLine::Scout), BOW_ATTACK_RANGE);
    assert_eq!(range(JobLine::Magic), STAFF_ATTACK_RANGE);
}

#[test]
fn a_bow_user_shoots_from_the_bow_range_when_unobstructed() {
    let at = first_attack_distance(duel_setup(BOW_ATTACK_RANGE, RANGE_RULE_VERSION, 1), PLAYER);
    assert!(at > MELEE_RANGE + 1.0, "근접 거리에서 쏘았다: {at}");
    assert!(at <= BOW_ATTACK_RANGE + 1e-6, "사거리 밖에서 쏘았다: {at}");
    assert!(
        at >= BOW_ATTACK_RANGE - 1.2 - 1e-6, // 적도 한 걸음(0.6) 다가온다
        "사거리보다 가까이서 쏘았다: {at}"
    );
}

#[test]
fn melee_attackers_still_strike_from_the_melee_range() {
    let at = first_attack_distance(duel_setup(MELEE_RANGE, RANGE_RULE_VERSION, 1), PLAYER);
    assert!(
        (MELEE_RANGE - 0.01..=MELEE_RANGE + 1e-6).contains(&at),
        "{at}"
    );
}

#[test]
fn records_before_version_24_ignore_the_range_input() {
    let old = duel_setup(BOW_ATTACK_RANGE, RANGE_RULE_VERSION - 1, 1);
    let state = start_battle(old.clone()).unwrap();
    assert_eq!(state.units[0].attack_range, MELEE_RANGE);
    assert!(first_attack_distance(old.clone(), PLAYER) <= MELEE_RANGE + 1e-6);
    // 입력이 없는 현재 규칙의 전투와 같은 결과다.
    let mut bare = old;
    bare.unit_ranges.clear();
    let (a, _) = run(duel_setup(BOW_ATTACK_RANGE, RANGE_RULE_VERSION - 1, 1));
    let (b, _) = run(bare);
    assert_eq!(a.units, b.units);
}

#[test]
fn the_effective_range_is_never_below_the_melee_range() {
    let state = start_battle(duel_setup(0.5, RANGE_RULE_VERSION, 1)).unwrap();
    assert_eq!(state.units[0].attack_range, MELEE_RANGE);
}

#[test]
fn a_ranged_unit_steps_back_while_waiting_when_a_melee_foe_closes_in() {
    let mut state = start_battle(duel_setup(BOW_ATTACK_RANGE, RANGE_RULE_VERSION, 3)).unwrap();
    let mut backed_off = false;
    let mut previous = state.units[0].position;
    while !state.is_finished() {
        step(&mut state, &[]).unwrap();
        let (me, foe) = (&state.units[0], &state.units[1]);
        let close = me.position.distance(foe.position) <= MELEE_RANGE + 0.7;
        if close && me.position.x < previous.x - 1e-9 && me.attack_cooldown > 0 {
            backed_off = true;
        }
        // 도주 구역에는 들어가지 않는다 (이탈하지 않는다).
        assert!(!state.config.in_flee_zone(me.position) || me.is_withdrawn() || me.fleeing);
        previous = me.position;
    }
    assert!(backed_off, "붙은 근접 적에게서 물러나지 않았다");
}

#[test]
fn a_ranged_unit_never_leaves_the_map_while_backing_off() {
    for seed in 0..40 {
        let mut state =
            start_battle(duel_setup(BOW_ATTACK_RANGE, RANGE_RULE_VERSION, seed)).unwrap();
        while !state.is_finished() {
            step(&mut state, &[]).unwrap();
            let p = state.units[0].position;
            assert!((0.0..=state.config.map_width).contains(&p.x));
            assert!((0.0..=state.config.map_height).contains(&p.y));
        }
    }
}

fn tally(range: f64, version: u32, battles: u64) -> Row {
    tally_with(duel_setup, range, version, battles)
}

fn tally_with(
    build: fn(f64, u32, u64) -> BattleSetup,
    range: f64,
    version: u32,
    battles: u64,
) -> Row {
    let mut row = Row::default();
    for seed in 0..battles {
        let (state, _) = run(build(range, version, seed));
        row.ticks += u64::from(state.tick);
        row.hp_left += f64::from(state.units[0].hp) / f64::from(state.units[0].stats.max_hp);
        match state.outcome {
            Some(BattleOutcome::Victory(_)) => row.wins += 1,
            Some(BattleOutcome::Defeat(_)) => row.defeats += 1,
            _ => row.other += 1,
        }
    }
    row
}

#[test]
fn a_ranged_duelist_does_not_stall_or_become_unbeatable_against_a_melee_foe() {
    // 같은 능력치의 근접 적과 겨루면 판이 늘 끝나고(시간 초과·무승부 없음) 근접 쪽이 이기는 판도 남는다 (카이팅으로 무적이 되지 않는다).
    let row = tally(BOW_ATTACK_RANGE, RANGE_RULE_VERSION, 100);
    assert_eq!(row.other, 0, "끝나지 않은 판이 있다");
    assert!(
        row.defeats >= 1 && row.wins >= 30,
        "승 {} 패 {}",
        row.wins,
        row.defeats
    );
    // 카이팅으로 시간을 끌지 않는다: 평균 전투 길이가 근접끼리 싸울 때의 1.6배 안이다.
    let melee = tally(MELEE_RANGE, RANGE_RULE_VERSION, 100);
    assert!(
        row.ticks * 10 <= melee.ticks * 16,
        "{} vs {}",
        row.ticks,
        melee.ticks
    );
}

#[test]
#[ignore = "전후 수치 표를 출력한다"]
fn before_after_table() {
    for (title, build) in [
        ("1대1", duel_setup as fn(f64, u32, u64) -> BattleSetup),
        ("3대3", group_setup),
    ] {
        println!("사거리 전후: 같은 능력치 {title} (아군 ↔ 근접 적), 시드 0..300");
        for (name, range) in [
            ("검·단검 1.5", MELEE_RANGE),
            ("지팡이 3.0", STAFF_ATTACK_RANGE),
            ("활 5.0", BOW_ATTACK_RANGE),
        ] {
            for (label, version) in [
                ("전(23)", RANGE_RULE_VERSION - 1),
                ("후(24)", RANGE_RULE_VERSION),
            ] {
                let n = 300;
                let r = tally_with(build, range, version, n);
                let n = n as f64;
                println!(
                    "{name:<12} {label:<7} 승률 {:>5.1}% 패 {:>5.1}% 무·이탈 {:>4.1}% 평균 {:>5.1}틱 남은 HP {:>4.1}%",
                    r.wins as f64 / n * 100.0,
                    r.defeats as f64 / n * 100.0,
                    r.other as f64 / n * 100.0,
                    r.ticks as f64 / n,
                    r.hp_left / n * 100.0,
                );
            }
        }
    }
}

/// 플레이어 첫 발의 공격 직전 거리(그 틱 시작 때 거리, 플레이어가 적보다 먼저 움직이므로 적의 이동은 이미 반영)와
/// 공격 대기 중 적과의 최소 거리. `direct` 면 첫 틱에 적 위치로 이동 명령을 내린다.
fn player_shots(version: u32, direct: bool) -> (f64, f64) {
    let mut state = start_battle(duel_setup(BOW_ATTACK_RANGE, version, 1)).unwrap();
    let foe_pos = state.units[1].position;
    let (mut first, mut closest) = (None, f64::MAX);
    for tick in 1..=40 {
        let before = distance(&state);
        let commands = if direct && tick == 1 {
            vec![(1, BattleCommand::MoveUnit { to: foe_pos })]
        } else {
            vec![]
        };
        let result = step(&mut state, &commands).unwrap();
        let shot = result
            .events
            .iter()
            .any(|e| matches!(e, BattleEvent::Attacked { attacker, .. } if *attacker == PLAYER));
        if shot {
            first.get_or_insert(before);
        } else if state.units[0].attack_cooldown > 0 {
            closest = closest.min(distance(&state));
        }
        if state.is_finished() {
            break;
        }
    }
    (first.expect("공격이 나가지 않았다"), closest)
}

#[test]
fn the_first_bow_shot_comes_within_one_step_of_the_range_in_both_modes() {
    for direct in [false, true] {
        let (first, _) = player_shots(RANGE_RULE_VERSION + 1, direct);
        assert!(
            (BOW_ATTACK_RANGE - 0.6..=BOW_ATTACK_RANGE + 1e-6).contains(&first),
            "direct={direct}: 첫 발 거리 {first}"
        );
    }
}

#[test]
fn direct_move_does_not_walk_through_the_target_while_waiting_for_the_cooldown() {
    let (_, closest) = player_shots(RANGE_RULE_VERSION + 1, true);
    // 적이 스스로 다가오는 만큼은 가까워지지만, 플레이어가 적 위로 걸어 들어가 겹치지는 않는다.
    assert!(closest >= MELEE_RANGE - 1e-6, "대기 중 겹쳤다: {closest}");
    // 옛 규칙(24)은 겹쳐 지나간다: 재생을 위해 동작을 그대로 둔다.
    let (_, old) = player_shots(RANGE_RULE_VERSION, true);
    assert!(old < MELEE_RANGE - 0.5, "{old} vs {closest}");
}

#[test]
fn direct_move_can_still_walk_away_from_a_foe_in_range() {
    use crate::battle::geometry::Vec2;
    let mut state = start_battle(duel_setup(BOW_ATTACK_RANGE, RANGE_RULE_VERSION + 1, 1)).unwrap();
    state.units[0].position = Vec2::new(20.0, 30.0);
    state.units[1].position = Vec2::new(23.0, 30.0);
    state.units[0].attack_cooldown = 5;
    let away = Vec2::new(5.0, 30.0);
    step(&mut state, &[(1, BattleCommand::MoveUnit { to: away })]).unwrap();
    assert!(state.units[0].position.x < 20.0 - 1e-6, "물러서지 않았다");
}
