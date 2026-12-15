//! 적 무리 점검: 시드 고정 전투를 여럿 돌려 부대 규모별 승률·전투 길이·플레이어 HP 손실을 낸다 (D-053 수치 조정용).
//! 표 출력: `cargo test -p living-world-rules group_balance -- --ignored --nocapture`.

use living_world_domain::monster::PackRange;
use living_world_domain::stats::Stats;

use super::fixtures::*;
use crate::battle::*;
use crate::encounter::{GroupInput, PackPick, group_size};

const BATTLES: u64 = 100;

/// 집계 한 줄.
#[derive(Debug, Default)]
struct Row {
    wins: u64,
    ticks: u64,
    /// 플레이어 HP 손실 비율 합 (승패 무관).
    player_loss: f64,
    /// 아군 전체 HP 손실 비율 합.
    side_loss: f64,
}

/// 레벨 `grown + 1` 모험가 (`domain` 의 성장 값과 같다).
const fn adventurer(grown: u32) -> Stats {
    Stats {
        max_hp: 70 + 10 * grown,
        max_mp: 22 + 6 * grown,
        attack: 8 + 2 * grown,
        defense: 4 + grown,
        accuracy: 5 + grown,
        evasion: 3 + grown,
    }
}

/// 늑대 (성장표 포함, 레벨 `level`): 야생 1레벨 값 + 레벨당 증가 (x10 단위 표, 내림).
fn wolf(level: u32) -> Stats {
    let up = level.saturating_sub(1);
    Stats {
        max_hp: 40 + 38 * up / 10,
        max_mp: 0,
        attack: 9 + 8 * up / 10,
        defense: 3 + 3 * up / 10,
        accuracy: 6 + 6 * up / 10,
        evasion: 6 + 6 * up / 10,
    }
}

fn boar() -> Stats {
    Stats {
        max_hp: 55,
        max_mp: 0,
        attack: 10,
        defense: 5,
        accuracy: 4,
        evasion: 2,
    }
}

/// 플레이어 레벨 `player_level` + 같은 레벨 포획 늑대 `tamed` 마리가 `foes` (능력치) 와 싸운다.
fn fight(player_level: u32, tamed: u64, foes: &[Stats]) -> Row {
    let mut row = Row::default();
    for seed in 0..BATTLES {
        let mut parts = vec![participant(
            1,
            Side::Allied,
            true,
            adventurer(player_level - 1),
        )];
        for i in 0..tamed {
            parts.push(participant(10 + i, Side::Allied, false, wolf(player_level)));
        }
        for (i, stats) in foes.iter().enumerate() {
            parts.push(participant(100 + i as u64, Side::Hostile, false, *stats));
        }
        let (state, ticks) = run(BattleSetup::new(BattleId(seed), seed, parts));
        row.ticks += u64::from(state.tick);
        row.wins += u64::from(matches!(state.outcome, Some(BattleOutcome::Victory(_))));
        let _ = ticks;
        let allied: Vec<&Combatant> = state
            .units
            .iter()
            .filter(|u| u.side == Side::Allied)
            .collect();
        let loss = |u: &Combatant| 1.0 - u.hp_ratio();
        row.player_loss += allied
            .iter()
            .filter(|u| u.is_player_character)
            .map(|u| loss(u))
            .sum::<f64>();
        row.side_loss += allied.iter().map(|u| loss(u)).sum::<f64>() / allied.len() as f64;
    }
    row
}

fn print(label: &str, row: &Row) {
    let n = BATTLES as f64;
    println!(
        "{label:<34} win {:>5.1}%  sec {:>5.1}  player_hp_lost {:>5.1}%  side_hp_lost {:>5.1}%",
        row.wins as f64 * 100.0 / n,
        row.ticks as f64 / n / 5.0,
        row.player_loss * 100.0 / n,
        row.side_loss * 100.0 / n,
    );
}

#[test]
#[ignore = "밸런스 표 출력용"]
fn print_group_balance_table() {
    println!("-- 현재(적 1마리)");
    print("Lv1 solo vs wolf x1", &fight(1, 0, &[wolf(1)]));
    print("Lv5 +7 tamed wolf vs wolf x1", &fight(5, 7, &[wolf(1)]));
    print("Lv9 +11 tamed wolf vs boar x1", &fight(9, 11, &[boar()]));
    println!("-- 무리");
    for n in 1..=5 {
        print(
            &format!("Lv1 solo vs wolf x{n}"),
            &fight(1, 0, &vec![wolf(1); n]),
        );
    }
    for n in [2usize, 3, 5, 7, 9] {
        print(
            &format!("Lv5 +7 tamed vs wolf x{n}"),
            &fight(5, 7, &vec![wolf(1); n]),
        );
    }
    for n in [4usize, 6, 8, 10, 12] {
        print(
            &format!("Lv9 +11 tamed vs wolf x{n}"),
            &fight(9, 11, &vec![wolf(1); n]),
        );
    }
}

/// 위험도 `danger` 에서 `species` 무리가 정해진 수만큼 나올 때의 집계 (기습 난수 0.25·0.75 두 가지의 평균).
fn scaled(player_level: u32, tamed: u64, danger: u8, foe: Stats, pack: PackRange) -> (u32, Row) {
    let mut allies = vec![adventurer(player_level - 1)];
    allies.extend((0..tamed).map(|_| wolf(player_level)));
    let mut row = Row::default();
    let mut counts = 0;
    for roll in [0.25, 0.75] {
        let count = group_size(&GroupInput {
            foe,
            pack: Some(pack),
            allies: &allies,
            danger,
            pick: PackPick::Roll(roll),
        });
        counts += count;
        let part = fight(player_level, tamed, &vec![foe; count as usize]);
        row.wins += part.wins;
        row.ticks += part.ticks;
        row.player_loss += part.player_loss;
        row.side_loss += part.side_loss;
    }
    (counts / 2, row)
}

#[test]
#[ignore = "밸런스 표 출력용"]
fn print_scaled_group_table() {
    let wolf_pack = PackRange {
        min: 2,
        max: 3,
        cap: 12,
    };
    println!("-- 스케일링 적용 (늑대 무리, 기습 난수 평균, 경험치 제외)");
    for (level, tamed, danger) in [
        (1, 0, 1),
        (2, 0, 1),
        (3, 0, 1),
        (5, 0, 1),
        (3, 2, 1),
        (5, 4, 1),
        (5, 7, 1),
        (5, 7, 4),
        (9, 11, 1),
        (9, 11, 3),
        (9, 11, 5),
    ] {
        let (count, row) = scaled(level, tamed, danger, wolf(1), wolf_pack);
        print(
            &format!("Lv{level} +{tamed} danger{danger} wolf~{count}"),
            &Row {
                wins: row.wins / 2,
                ticks: row.ticks / 2,
                player_loss: row.player_loss / 2.0,
                side_loss: row.side_loss / 2.0,
            },
        );
    }
}
