//! 적 무리 점검: 시드 고정 전투를 여럿 돌려 부대 규모별 승률·전투 길이·플레이어 HP 손실을 낸다 (D-053 수치 조정용).
//! 표 출력: `cargo test -p living-world-rules group_balance -- --ignored --nocapture`.

use std::env::var_os;

use living_world_domain::EntityId;
use living_world_domain::attributes::Attributes;
use living_world_domain::character::exp_for_level;
use living_world_domain::monster::PackRange;

use super::fixtures::*;
use crate::battle::*;
use crate::encounter::{DepthTier, GroupInput, PackPick, group_size, leader_stats, scaled_reward};
use crate::growth::{party_xp_share, xp_split};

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

struct Species {
    stats: fn(u32) -> Attributes,
    xp: u32,
    growth: bool,
    pack: PackRange,
    /// 종 이동 속도 % (시드 값, D-056).
    speed: u32,
    /// 종이 쓰는 카탈로그 스킬과 우두머리가 더하는 스킬 (D-081). 환경 변수 `NO_ENEMY_SKILLS` 가 있으면 쓰지 않는다 (이전 표와 비교).
    skills: Vec<Ability>,
    leader_skills: Vec<Ability>,
}

/// 시드 속도. 환경 변수 `FLAT_SPEED` 가 있으면 모두 100 (D-056 이전과 같은 비교 기준).
fn seeded_speed(percent: u32) -> u32 {
    if var_os("FLAT_SPEED").is_some() {
        100
    } else {
        percent
    }
}

/// 레벨 `grown + 1` 모험가 (`domain` 의 성장 값과 같다).
const fn adventurer(grown: u32) -> Attributes {
    Attributes {
        max_hp: 70 + 10 * grown,
        max_mp: 22 + 6 * grown,
        attack: 8 + 2 * grown,
        defense: 4 + grown,
        accuracy: 5 + grown,
        evasion: 3 + grown,
    }
}

/// 늑대 (성장표 포함, 레벨 `level`): 야생 1레벨 값 + 레벨당 증가 (x10 단위 표, 내림).
fn wolf(level: u32) -> Attributes {
    let up = level.saturating_sub(1);
    Attributes {
        max_hp: 40 + 38 * up / 10,
        max_mp: 0,
        attack: 9 + 8 * up / 10,
        defense: 3 + 3 * up / 10,
        accuracy: 6 + 6 * up / 10,
        evasion: 6 + 6 * up / 10,
    }
}

fn boar() -> Attributes {
    Attributes {
        max_hp: 55,
        max_mp: 0,
        attack: 10,
        defense: 5,
        accuracy: 4,
        evasion: 2,
    }
}

/// 속도를 모두 기준(100)으로 두고 싸운다 (속도 도입 전과 같은 조건의 표용).
fn fight(player_level: u32, tamed: u64, foes: &[Attributes]) -> Row {
    fight_at(player_level, tamed, foes, [100, 100], &[])
}

/// 플레이어 레벨 `player_level` + 같은 레벨 포획 늑대 `tamed` 마리가 `foes` (능력치) 와 싸운다.
/// `speeds` 는 [적, 포획 늑대] 의 이동 속도 %.
fn fight_at(
    player_level: u32,
    tamed: u64,
    foes: &[Attributes],
    speeds: [u32; 2],
    foe_skills: &[Vec<Ability>],
) -> Row {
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
        let mut setup = BattleSetup::new(BattleId(seed), seed, parts);
        setup.unit_speeds = (0..tamed)
            .map(|i| (EntityId(10 + i), speeds[1]))
            .chain((0..foes.len() as u64).map(|i| (EntityId(100 + i), speeds[0])))
            .collect();
        setup.unit_skills = foe_skills
            .iter()
            .enumerate()
            .map(|(i, skills)| (EntityId(100 + i as u64), skills.clone()))
            .collect();
        let (state, ticks) = run(setup);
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
    print("Lv9 +11 tamed wolf vs boar x1", &fight(9, 8, &[boar()]));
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
            &fight(9, 8, &vec![wolf(1); n]),
        );
    }
}

/// 위험도 `danger` 에서 `species` 무리가 정해진 수만큼 나올 때의 집계 (기습 난수 0.25·0.75 두 가지의 평균).
fn scaled(
    player_level: u32,
    tamed: u64,
    danger: u8,
    foe: Attributes,
    pack: PackRange,
) -> (u32, Row) {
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
            depth: DepthTier::Edge,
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
        (5, 8, 1),
        (5, 8, 4),
        (9, 8, 1),
        (9, 8, 3),
        (9, 8, 5),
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

/// 레벨 `level` 에서 다음 레벨까지 필요한 전투 수 (플레이어 몫 `per_fight` 경험치, 올림).
fn fights_to_next(level: u32, per_fight: u64) -> u64 {
    let need = exp_for_level(level + 1) - exp_for_level(level);
    need.div_ceil(per_fight.max(1))
}

/// 늑대 무리와의 한 전투에서 플레이어가 받는 경험치 (분할 전, 후). 아군은 플레이어 + 같은 레벨 포획 늑대 `tamed` 마리.
fn xp_per_fight(level: u32, tamed: u64) -> (u64, u64, u64, u32) {
    let mut allies = vec![adventurer(level - 1)];
    allies.extend((0..tamed).map(|_| wolf(level)));
    let count = group_size(&GroupInput {
        foe: wolf(1),
        pack: Some(PackRange {
            min: 2,
            max: 3,
            cap: 12,
        }),
        allies: &allies,
        danger: 1,
        depth: DepthTier::Edge,
        pick: PackPick::Roll(0.5),
    });
    let total = u64::from(count) * 30;
    let n = 1 + tamed;
    (30, xp_split(total, n), party_xp_share(total, n), count)
}

#[test]
#[ignore = "밸런스 표 출력용"]
fn print_leveling_table() {
    println!(
        "레벨 | 혼자(#219 이전→D-053→D-055) | 부대 4 | 부대 8  — 칸은 '다음 레벨까지 전투 수'"
    );
    for level in 1..=9 {
        let cell = |tamed: u64| {
            let (before, split, party, count) = xp_per_fight(level, tamed);
            format!(
                "{:>3}→{:>3}→{:>3} (적{count:>2}, 몫 {party:>2})",
                fights_to_next(level, before),
                fights_to_next(level, split),
                fights_to_next(level, party)
            )
        };
        println!(
            "Lv{level}→{} | {} | {} | {}",
            level + 1,
            cell(0),
            cell(4),
            cell(8)
        );
    }
}

/// 깊이 단계별 한 줄: 같은 부대·위험도에서 단계만 바꿔 마릿수·레벨·우두머리·보상과 전투 결과를 낸다 (D-054).
fn tier_row(
    label: &str,
    player_level: u32,
    tamed: u64,
    danger: u8,
    species: Species,
    tier: DepthTier,
) {
    let mut allies = vec![adventurer(player_level - 1)];
    allies.extend((0..tamed).map(|_| wolf(player_level)));
    let level = if species.growth {
        (1 + tier.level_bonus()).min(player_level)
    } else {
        1
    };
    let foe = (species.stats)(level);
    let count = group_size(&GroupInput {
        foe,
        pack: Some(species.pack),
        allies: &allies,
        danger,
        depth: tier,
        pick: PackPick::Roll(0.5),
    });
    let leader = tier.has_leader() && count > 1;
    let mut foes = vec![foe; count as usize];
    if leader {
        foes[0] = leader_stats(foe);
    }
    let foe_skills: Vec<Vec<Ability>> = (0..count)
        .map(|i| {
            if var_os("NO_ENEMY_SKILLS").is_some() {
                return Vec::new();
            }
            let mut list = species.skills.clone();
            if leader && i == 0 {
                list.extend(species.leader_skills.iter().copied());
            }
            list
        })
        .collect();
    let xp: u32 = (0..count)
        .map(|i| scaled_reward(species.xp, tier, leader && i == 0))
        .sum();
    let row = fight_at(
        player_level,
        tamed,
        &foes,
        [seeded_speed(species.speed), seeded_speed(120)],
        &foe_skills,
    );
    let n = BATTLES as f64;
    println!(
        "{label:<22} {tier:?}: 적 {count:>2}{} Lv{level} 경험치/마리 {} 합 {xp:>3}  승 {:>5.1}%  {:>4.1}초  플레이어 {:>4.1}%  부대 {:>4.1}%",
        if leader { "(우두머리)" } else { "" },
        scaled_reward(species.xp, tier, false),
        row.wins as f64 * 100.0 / n,
        row.ticks as f64 / n / 5.0,
        row.player_loss * 100.0 / n,
        row.side_loss * 100.0 / n,
    );
}

fn orc(_level: u32) -> Attributes {
    Attributes {
        max_hp: 70,
        max_mp: 0,
        attack: 12,
        defense: 6,
        accuracy: 7,
        evasion: 4,
    }
}

#[test]
#[ignore = "밸런스 표 출력용"]
fn print_tier_table() {
    let wolves = || Species {
        stats: wolf,
        xp: 30,
        growth: true,
        pack: PackRange {
            min: 2,
            max: 3,
            cap: 12,
        },
        speed: 120,
        skills: vec![],
        leader_skills: vec![],
    };
    let orcs = || Species {
        stats: orc,
        xp: 60,
        growth: false,
        pack: PackRange {
            min: 2,
            max: 3,
            cap: 8,
        },
        speed: 90,
        skills: vec![Ability::Guard],
        leader_skills: vec![Ability::PowerStrike],
    };
    let tiers = [
        DepthTier::Edge,
        DepthTier::Mid,
        DepthTier::Deep,
        DepthTier::Core,
    ];
    for tier in tiers {
        tier_row("Lv5 혼자 늑대 위험2", 5, 0, 2, wolves(), tier);
    }
    for tier in tiers {
        tier_row("Lv5+포획8 늑대 위험2", 5, 8, 2, wolves(), tier);
    }
    for tier in tiers {
        tier_row("Lv9+포획8 늑대 위험2", 9, 8, 2, wolves(), tier);
    }
    for tier in tiers {
        tier_row("Lv5 혼자 오크 위험2", 5, 0, 2, orcs(), tier);
    }
    for tier in tiers {
        tier_row("Lv5+포획8 오크 위험4", 5, 8, 4, orcs(), tier);
    }
    for tier in tiers {
        tier_row("Lv9+포획8 오크 위험4", 9, 8, 4, orcs(), tier);
    }
}
