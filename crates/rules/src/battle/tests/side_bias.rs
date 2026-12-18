//! 진영 쏠림 점검 (SRV-452): 능력치가 같은 3대3 에서 아군 승률.
//! 표 출력: `cargo test -p living-world-rules side_bias -- --ignored --nocapture`.

use living_world_domain::attributes::Attributes;
use living_world_domain::unit::Tactic;

use super::fixtures::*;
use crate::battle::*;

fn even() -> Attributes {
    stats(100, 12, 8)
}

fn side_wins(
    allied: usize,
    hostile: usize,
    tactic: Tactic,
    flip: bool,
    seeds: u64,
) -> (u64, u64, u64) {
    let (mut a, mut h, mut other) = (0, 0, 0);
    for seed in 0..seeds {
        let mut parts = Vec::new();
        for i in 0..allied {
            let mut p = participant(1 + i as u64, Side::Allied, i == 0, even());
            p.tactic = tactic;
            parts.push(p);
        }
        for i in 0..hostile {
            let mut p = participant(100 + i as u64, Side::Hostile, false, even());
            p.tactic = tactic;
            parts.push(p);
        }
        if flip {
            parts.reverse();
            // 플레이어가 맨 앞이어야 하는 제약은 없다.
        }
        let (state, _) = run(BattleSetup::new(BattleId(seed), seed, parts));
        match state.outcome {
            Some(BattleOutcome::Victory(_)) => a += 1,
            Some(BattleOutcome::Defeat(_)) => h += 1,
            _ => other += 1,
        }
    }
    (a, h, other)
}

/// 대칭 판정: 각 진영의 대장(아군 = 플레이어 1번, 적 = 100번)이 먼저 쓰러진 쪽이 진다.
/// 실제 규칙은 플레이어가 쓰러지면 곧바로 패배라 아군만 한 목숨이다 (`outcome::judge`).
/// 반환: (아군 대장이 이긴 판, 진 판).
fn leader_duel(n: usize, tactic: Tactic, flip: bool, seeds: u64) -> (u64, u64) {
    let (mut won, mut lost) = (0, 0);
    for seed in 0..seeds {
        let mut parts = Vec::new();
        for i in 0..n {
            let mut p = participant(1 + i as u64, Side::Allied, i == 0, even());
            p.tactic = tactic;
            parts.push(p);
        }
        for i in 0..n {
            let mut p = participant(100 + i as u64, Side::Hostile, false, even());
            p.tactic = tactic;
            parts.push(p);
        }
        if flip {
            parts.reverse();
        }
        let (_, ticks) = run(BattleSetup::new(BattleId(seed), seed, parts));
        let first_leader_down = ticks
            .iter()
            .flat_map(|t| t.events.iter())
            .find_map(|e| match e {
                BattleEvent::Defeated { unit } if unit.0 == 1 || unit.0 == 100 => Some(unit.0),
                _ => None,
            });
        match first_leader_down {
            Some(100) => won += 1,
            _ => lost += 1,
        }
    }
    (won, lost)
}

#[test]
#[ignore = "점검 표 출력용"]
fn print_side_bias() {
    for tactic in [Tactic::Attack, Tactic::Balanced] {
        for n in [1, 2, 3] {
            for flip in [false, true] {
                let real = side_wins(n, n, tactic, flip, 300);
                let duel = leader_duel(n, tactic, flip, 300);
                println!(
                    "{tactic:?} {n}v{n} flip={flip}: 실제 아군 {} 적 {} 기타 {} | 대칭(대장 먼저 쓰러짐) 아군 {} 적 {}",
                    real.0, real.1, real.2, duel.0, duel.1
                );
            }
        }
    }
}

/// 같은 능력치 3대3 에서 아군 승률이 쏠리는 원인은 규칙의 비대칭이다: 플레이어 한 명이 쓰러지면
/// 전투가 끝나는데 적은 전원이 쓰러져야 끝난다. 양쪽에 같은 "대장 한 목숨" 판정을 주면 승부가 비슷해진다.
#[test]
fn equal_three_vs_three_is_even_when_both_leaders_are_one_life() {
    let (a_won, a_lost) = leader_duel(3, Tactic::Attack, false, 300);
    let (b_won, b_lost) = leader_duel(3, Tactic::Attack, true, 300);
    let percent = (a_won + b_won) * 100 / (a_won + a_lost + b_won + b_lost);
    assert!((40..=60).contains(&percent), "대칭 아군 승률 {percent}%");
}

/// 실제 규칙(플레이어 한 목숨)에서는 같은 능력치 3대3 이 여전히 적 쪽으로 쏠린다 — 설계 의도이며 엔진 오류가 아니다.
/// 행동 순서를 민첩 순·시드 동률로 바꾼 뒤(26)에는 목록 순서 선공 이점이 없어 옛 1% 에서 약 25% 로 올라왔다.
#[test]
fn real_rule_three_vs_three_favors_the_side_without_a_lone_life() {
    let (allied, hostile, _) = side_wins(3, 3, Tactic::Attack, false, 300);
    assert!(allied * 2 < hostile, "아군 {allied} 적 {hostile}");
}

/// 목록 순서 선공 이점이 없다 (26): 같은 능력치 1대1 에서 목록 순서를 뒤집어도 아군 승률이 같고 절반 근처다.
#[test]
fn equal_one_vs_one_has_no_list_position_bias() {
    let (a_won, a_lost) = leader_duel(1, Tactic::Attack, false, 300);
    let (b_won, b_lost) = leader_duel(1, Tactic::Attack, true, 300);
    assert_eq!((a_won, a_lost), (b_won, b_lost));
    let percent = a_won * 100 / (a_won + a_lost);
    assert!((42..=58).contains(&percent), "1대1 아군 승률 {percent}%");
}
