//! 도주·보상 비율 점검: 시드 고정 전투를 여럿 돌려 도주율과 보상률을 낸다 (D-016 수치 조정용).
//! 표 출력: `cargo test -p living-world-rules flee_balance -- --ignored --nocapture`.

use living_world_domain::EntityId;
use living_world_domain::attributes::Attributes;

use super::fixtures::*;
use crate::battle::*;

/// 플레이어 쪽 능력치: 레벨 1·3·5 모험가 (`domain` 의 성장 값과 같다).
const PLAYERS: [(&str, Attributes); 3] = [
    ("Lv1", adventurer(0)),
    ("Lv3", adventurer(2)),
    ("Lv5", adventurer(4)),
];

/// 적: (이름, 능력치, 경험치, 골드). `static_world.json` 의 값이다.
const FOES: [(&str, Attributes, u32, u32); 3] = [
    ("forest_boar", foe(55, 10, 5, 4, 2), 35, 0),
    ("wolf", foe(40, 9, 3, 6, 6), 30, 0),
    ("orc_scout", foe(70, 12, 6, 7, 4), 60, 15),
];

const BATTLES: u64 = 200;

/// 종별 겁 (`species.json`): 멧돼지 30, 늑대 40, 오크 정찰병 20. 겁 많은 약한 동물(80)은 가상 종이다.
const TIMIDITY: [(&str, u32); 4] = [
    ("forest_boar", 30),
    ("wolf", 40),
    ("orc_scout", 20),
    ("timid_80", 80),
];

/// 한 조합의 집계: 이탈한 적·보상을 받은 승리·전체 승리·패배 횟수.
#[derive(Debug, Default)]
struct Tally {
    fled: u64,
    player_fled: u64,
    rewarded: u64,
    victories: u64,
    defeats: u64,
}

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

const fn foe(max_hp: u32, attack: u32, defense: u32, accuracy: u32, evasion: u32) -> Attributes {
    Attributes {
        max_hp,
        max_mp: 0,
        attack,
        defense,
        accuracy,
        evasion,
    }
}

fn tally(player: Attributes, enemy: (Attributes, u32, u32)) -> Tally {
    let mut out = Tally::default();
    for seed in 0..BATTLES {
        let mut p = duel(player, enemy.0);
        p[1].bounty.experience = enemy.1;
        p[1].bounty.gold = enemy.2;
        let (state, ticks) = run(BattleSetup::new(BattleId(seed), seed, p));
        out.fled += u64::from(ticks.last().unwrap().records[1].withdrawn);
        match state.outcome {
            Some(BattleOutcome::Victory(r)) => {
                out.victories += 1;
                out.rewarded += u64::from(r.experience + r.gold > 0);
            }
            Some(BattleOutcome::Defeat(_)) => out.defeats += 1,
            Some(BattleOutcome::Fled) => out.player_fled += 1,
            _ => {}
        }
    }
    out
}

fn pct(count: u64) -> f64 {
    count as f64 * 100.0 / BATTLES as f64
}

#[test]
#[ignore = "밸런스 표 출력용"]
fn print_flee_balance_table() {
    println!("player foe foe_fled% rewarded% victory% defeat% player_fled%");
    for (player_name, player) in PLAYERS {
        for (name, stats, exp, gold) in FOES {
            let t = tally(player, (stats, exp, gold));
            println!(
                "{player_name} {name} {:.1} {:.1} {:.1} {:.1} {:.1}",
                pct(t.fled),
                pct(t.rewarded),
                pct(t.victories),
                pct(t.defeats),
                pct(t.player_fled)
            );
        }
    }
}

#[test]
#[cfg_attr(not(feature = "slow"), ignore = "slow: cargo test --features slow")]
fn a_single_phase0_foe_usually_ends_with_a_reward() {
    for (_, player) in PLAYERS {
        for (_, stats, exp, gold) in FOES {
            let t = tally(player, (stats, exp, gold));
            // 이긴 판의 대부분이 보상으로 끝나야 한다 (무보상 이탈은 드물다).
            assert!(t.rewarded * 100 >= t.victories * 90, "{t:?}");
        }
    }
}

fn tally_v(player: Attributes, foe: (Attributes, u32, u32), timidity: u32, version: u32) -> Tally {
    let mut out = Tally::default();
    for seed in 0..BATTLES {
        let mut p = duel(player, foe.0);
        p[1].bounty.experience = foe.1;
        p[1].bounty.gold = foe.2;
        let mut setup = BattleSetup::new(BattleId(seed), seed, p);
        setup.config.rule_version = version;
        setup.unit_temper = vec![(
            EntityId(2),
            Temper {
                timidity,
                provoked: false,
            },
        )];
        let (state, ticks) = run(setup);
        out.fled += u64::from(ticks.last().unwrap().records[1].withdrawn);
        match state.outcome {
            Some(BattleOutcome::Victory(r)) => {
                out.victories += 1;
                out.rewarded += u64::from(r.experience + r.gold > 0);
            }
            Some(BattleOutcome::Defeat(_)) => out.defeats += 1,
            Some(BattleOutcome::Fled) => out.player_fled += 1,
            _ => {}
        }
    }
    out
}

#[test]
#[ignore = "밸런스 표 출력용"]
fn print_v20_flee_rate_by_timidity() {
    println!("player foe timidity v19_fled% v20_fled% v20_victory% v20_defeat%");
    let mut hostile = (0.0, 0u32);
    let mut timid = (0.0, 0u32);
    for (player_name, player) in PLAYERS {
        for (name, stats, exp, gold) in
            FOES.iter()
                .copied()
                .chain([("timid_80", foe(40, 8, 3, 5, 5), 20, 0)])
        {
            let timidity = TIMIDITY.iter().find(|(n, _)| *n == name).unwrap().1;
            let old = tally_v(player, (stats, exp, gold), timidity, 19);
            let new = tally_v(player, (stats, exp, gold), timidity, 20);
            println!(
                "{player_name} {name} {timidity} {:.1} {:.1} {:.1} {:.1}",
                pct(old.fled),
                pct(new.fled),
                pct(new.victories),
                pct(new.defeats)
            );
            let bucket = if timidity >= 70 {
                &mut timid
            } else {
                &mut hostile
            };
            bucket.0 += pct(new.fled);
            bucket.1 += 1;
        }
    }
    println!(
        "avg hostile(<70) {:.1}%  avg timid(>=70) {:.1}%",
        hostile.0 / f64::from(hostile.1),
        timid.0 / f64::from(timid.1)
    );
}
