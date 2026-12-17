//! 능력치 입력(치명타·이동 속도, D-138) 전후 비교: 같은 캐릭터가 같은 상대와 싸운 승률·전투 길이·남은 HP.
//! 표 출력: `cargo test -p living-world-rules stat_balance -- --ignored --nocapture`.
//! "전 = 입력 없음(치명타 0·이동 100)", "후 = 능력치에서 나온 값".

use living_world_domain::EntityId;
use living_world_domain::attributes::Attributes;
use living_world_domain::character::{Character, ProficiencyBonus, WeaponProficiency};
use living_world_domain::ids::ItemId;
use living_world_domain::item::WeaponType;
use living_world_domain::stats::BaseStats;
use living_world_domain::unit::{UnitRarity, UnitStatSheet};
use living_world_domain::world::static_world;

use super::fixtures::*;
use crate::attributes::{combat_derived, unit_combat_derived};
use crate::battle::*;
use crate::tests::character_at;

const BATTLES: u64 = 200;
const LEVELS: [u32; 5] = [5, 20, 50, 100, 300];

/// 배분 방식: 권장(고르게), 민첩 극단, 힘 극단.
#[derive(Clone, Copy)]
enum Build {
    Even,
    AgilityHeavy,
    StrengthHeavy,
}

#[derive(Default)]
struct Row {
    wins: u64,
    defeats: u64,
    fled: u64,
    ticks: u64,
    hp_left: f64,
}

fn hero(level: u32, build: Build, mastery: u32) -> Character {
    let mut hero = character_at("a");
    hero.level = level;
    hero.equipment.weapon = Some(ItemId::new("dagger"));
    hero.weapon_proficiency = vec![WeaponProficiency {
        weapon_type: WeaponType::Dagger,
        counter: mastery,
    }];
    let points = level - 1;
    hero.allocated = match build {
        Build::Even => BaseStats {
            strength: points / 4,
            vitality: points / 4,
            agility: points / 4,
            intellect: points / 4,
        },
        Build::AgilityHeavy => BaseStats {
            agility: points,
            ..BaseStats::default()
        },
        Build::StrengthHeavy => BaseStats {
            strength: points,
            ..BaseStats::default()
        },
    };
    hero
}

/// 같은 레벨 대등한 적: 플레이어 직업 표 값의 70~90% 선의 단순 몬스터.
fn foe(level: u32) -> Attributes {
    let up = level - 1;
    Attributes {
        max_hp: 60 + 10 * up,
        max_mp: 0,
        attack: 8 + 2 * up,
        defense: 3 + up / 2,
        accuracy: 5 + up,
        evasion: 4 + up,
    }
}

fn fight(hero: &Character, with_inputs: bool, foes: u64) -> Row {
    let items = static_world().unwrap().items;
    let stats = hero.effective_stats(&items, ProficiencyBonus::default());
    let derived = combat_derived(hero, &items);
    let mut row = Row::default();
    for seed in 0..BATTLES {
        let mut parts = vec![participant(1, Side::Allied, true, stats)];
        for i in 0..foes {
            parts.push(participant(100 + i, Side::Hostile, false, foe(hero.level)));
        }
        let mut setup = BattleSetup::new(BattleId(seed), seed, parts);
        if with_inputs {
            setup.unit_combat = vec![(
                EntityId(1),
                UnitCombat {
                    crit_basis_points: derived.crit_basis_points,
                    attack_speed_percent: derived.attack_speed_percent,
                },
            )];
            setup.unit_speeds = vec![(EntityId(1), derived.move_speed_percent)];
        }
        let (state, _) = run(setup);
        row.ticks += u64::from(state.tick);
        row.wins += u64::from(matches!(state.outcome, Some(BattleOutcome::Victory(_))));
        row.defeats += u64::from(matches!(state.outcome, Some(BattleOutcome::Defeat(_))));
        row.fled += u64::from(matches!(state.outcome, Some(BattleOutcome::Fled)));
        row.hp_left += state.units[0].hp_ratio();
    }
    row
}

#[test]
#[ignore = "수치 표 출력용"]
fn stat_balance_table() {
    println!(
        "빌드|레벨|숙련|입력(치명%/이동%/공속%)|적수|전 승/패/이탈 %/틱/HP잔량|후 승/패/이탈 %/틱/HP잔량"
    );
    for (name, build) in [
        ("권장", Build::Even),
        ("민첩극단", Build::AgilityHeavy),
        ("힘극단", Build::StrengthHeavy),
    ] {
        for (level, mastery) in LEVELS
            .into_iter()
            .flat_map(|level| [(level, 0), (level, 400)])
        {
            let h = hero(level, build, mastery);
            let d = combat_derived(&h, &static_world().unwrap().items);
            {
                let foes = 1;
                let (a, b) = (fight(&h, false, foes), fight(&h, true, foes));
                let n = BATTLES as f64;
                let cell = |r: &Row| {
                    format!(
                        "{:.0}%/{:.0}%/{:.0}%/{:.0}/{:.2}",
                        100.0 * r.wins as f64 / n,
                        100.0 * r.defeats as f64 / n,
                        100.0 * r.fled as f64 / n,
                        r.ticks as f64 / n,
                        r.hp_left / n
                    )
                };
                println!(
                    "{name}|{level}|{mastery}|{:.1}/{}/{}|{foes}|{}|{}",
                    f64::from(d.crit_basis_points) / 100.0,
                    d.move_speed_percent,
                    d.attack_speed_percent,
                    cell(&a),
                    cell(&b)
                );
            }
        }
    }
}

/// 부대 전투 시뮬레이션의 일반 희귀도 유닛 시트: 기본 힘10·체력10·민첩10·지능4, 성장 0.8/0.8/0.6/0.
fn unit_sheet() -> UnitStatSheet {
    UnitStatSheet::new(
        UnitRarity::Common,
        BaseStats {
            strength: 10,
            vitality: 10,
            agility: 10,
            intellect: 4,
        },
        BaseStats {
            strength: 800,
            vitality: 800,
            agility: 600,
            intellect: 0,
        },
    )
}

/// 부대 전투: 플레이어(권장 빌드, 입력 있음) + 일반 희귀도 용병 `allies` 명이 레벨이 같은 적 `allies + 1` 마리와 싸운다.
/// "전 = 유닛 0/100/100(규칙 18)", "후 = 유닛도 능력치에서 나온 값(규칙 19)". 유닛 스탯은 기본 힘10·체력10·민첩10·지능4, 성장 0.8/0.8/0.6/0.
fn army_fight(level: u32, allies: u64, unit_inputs: bool) -> Row {
    let items = static_world().unwrap().items;
    let hero = hero(level, Build::Even, 0);
    let hero_stats = hero.effective_stats(&items, ProficiencyBonus::default());
    let hero_derived = combat_derived(&hero, &items);
    let sheet = unit_sheet();
    let unit_stats = sheet.derived(level).unwrap();
    let unit_derived = unit_combat_derived(sheet.totals(level).unwrap().agility, 100);
    let mut row = Row::default();
    for seed in 0..BATTLES {
        let mut parts = vec![participant(1, Side::Allied, true, hero_stats)];
        for i in 0..allies {
            parts.push(participant(10 + i, Side::Allied, false, unit_stats));
        }
        for i in 0..=allies {
            parts.push(participant(100 + i, Side::Hostile, false, foe(level)));
        }
        let mut setup = BattleSetup::new(BattleId(seed), seed, parts);
        setup.unit_combat = vec![(
            EntityId(1),
            UnitCombat {
                crit_basis_points: hero_derived.crit_basis_points,
                attack_speed_percent: hero_derived.attack_speed_percent,
            },
        )];
        setup.unit_speeds = vec![(EntityId(1), hero_derived.move_speed_percent)];
        if unit_inputs {
            for i in 0..allies {
                setup.unit_combat.push((
                    EntityId(10 + i),
                    UnitCombat {
                        crit_basis_points: unit_derived.crit_basis_points,
                        attack_speed_percent: unit_derived.attack_speed_percent,
                    },
                ));
                setup
                    .unit_speeds
                    .push((EntityId(10 + i), unit_derived.move_speed_percent));
            }
        }
        let (state, _) = run(setup);
        row.ticks += u64::from(state.tick);
        row.wins += u64::from(matches!(state.outcome, Some(BattleOutcome::Victory(_))));
        row.defeats += u64::from(matches!(state.outcome, Some(BattleOutcome::Defeat(_))));
        row.fled += u64::from(matches!(state.outcome, Some(BattleOutcome::Fled)));
        row.hp_left += state.units[0].hp_ratio();
    }
    row
}

#[test]
#[ignore = "수치 표 출력용"]
fn stat_balance_army_table() {
    println!(
        "레벨|유닛수|유닛 입력(치명%/이동%/공속%)|전 승/패/이탈 %/틱/플레이어HP잔량|후 승/패/이탈 %/틱/플레이어HP잔량"
    );
    for level in [5, 20, 50, 100] {
        for allies in [2, 4] {
            let (a, b) = (
                army_fight(level, allies, false),
                army_fight(level, allies, true),
            );
            let n = BATTLES as f64;
            let cell = |r: &Row| {
                format!(
                    "{:.0}%/{:.0}%/{:.0}%/{:.0}/{:.2}",
                    100.0 * r.wins as f64 / n,
                    100.0 * r.defeats as f64 / n,
                    100.0 * r.fled as f64 / n,
                    r.ticks as f64 / n,
                    r.hp_left / n
                )
            };
            let agility = unit_sheet().totals(level).unwrap().agility;
            let d = unit_combat_derived(agility, 100);
            println!(
                "{level}|{allies}|{:.1}/{}/{}|{}|{}",
                f64::from(d.crit_basis_points) / 100.0,
                d.move_speed_percent,
                d.attack_speed_percent,
                cell(&a),
                cell(&b)
            );
        }
    }
}

/// 같은 레벨 대등한 적 `foes` 마리와 싸울 때 적이 도주로 전투를 떠난 비율(S11a, D-142): (적 수 대비 %, 한 마리라도 떠난 판 %, 승 %, 패 %).
fn flee_rates(level: u32, foes: u64, timidity: u32, version: u32) -> [f64; 5] {
    let items = static_world().unwrap().items;
    let hero = hero(level, Build::Even, 0);
    let stats = hero.effective_stats(&items, ProficiencyBonus::default());
    let derived = combat_derived(&hero, &items);
    let (mut fled, mut battles_with_flee, mut started, mut wins, mut defeats) =
        (0u64, 0u64, 0u64, 0u64, 0u64);
    for seed in 0..BATTLES {
        let mut parts = vec![participant(1, Side::Allied, true, stats)];
        for i in 0..foes {
            parts.push(participant(100 + i, Side::Hostile, false, foe(level)));
        }
        let mut setup = BattleSetup::new(BattleId(seed), seed, parts);
        setup.config.rule_version = version;
        setup.unit_combat = vec![(
            EntityId(1),
            UnitCombat {
                crit_basis_points: derived.crit_basis_points,
                attack_speed_percent: derived.attack_speed_percent,
            },
        )];
        setup.unit_speeds = vec![(EntityId(1), derived.move_speed_percent)];
        setup.unit_temper = (0..foes)
            .map(|i| {
                (
                    EntityId(100 + i),
                    Temper {
                        timidity,
                        provoked: false,
                    },
                )
            })
            .collect();
        let (state, _) = run(setup);
        let withdrawn = state
            .units
            .iter()
            .filter(|u| u.side == Side::Hostile && u.is_withdrawn())
            .count();
        started += state
            .units
            .iter()
            .filter(|u| u.side == Side::Hostile && (u.fleeing || u.is_withdrawn()))
            .count() as u64;
        fled += withdrawn as u64;
        battles_with_flee += u64::from(withdrawn > 0);
        wins += u64::from(matches!(state.outcome, Some(BattleOutcome::Victory(_))));
        defeats += u64::from(matches!(state.outcome, Some(BattleOutcome::Defeat(_))));
    }
    let n = BATTLES as f64;
    [
        100.0 * started as f64 / (n * foes as f64),
        100.0 * fled as f64 / (n * foes as f64),
        100.0 * battles_with_flee as f64 / n,
        100.0 * wins as f64 / n,
        100.0 * defeats as f64 / n,
    ]
}

#[test]
#[ignore = "수치 표 출력용"]
fn stat_balance_flee_table() {
    println!(
        "레벨|적수|겁|v19 도주 시작%/이탈%|v20 도주 시작%/이탈%/한 마리라도 이탈한 판%/승%/패%"
    );
    // 평균은 겁 20·30·40(적대 종)과 80(겁 많은 종)으로 나눠 (도주 시작, 이탈) 을 낸다.
    let mut groups = [[0.0f64; 2]; 2];
    let mut counts = [0.0f64; 2];
    for level in [5, 20, 50] {
        for foes in [1, 3] {
            for timidity in [0, 20, 30, 40, 80] {
                let old = flee_rates(level, foes, timidity, 19);
                let new = flee_rates(level, foes, timidity, 20);
                println!(
                    "{level}|{foes}|{timidity}|{:.1}/{:.1}|{:.1}/{:.1}/{:.1}/{:.0}/{:.0}",
                    old[0], old[1], new[0], new[1], new[2], new[3], new[4]
                );
                let group = match timidity {
                    0 => continue,
                    80 => 1,
                    _ => 0,
                };
                groups[group][0] += new[0];
                groups[group][1] += new[1];
                counts[group] += 1.0;
            }
        }
    }
    println!(
        "v20 평균 도주 시작/이탈: 적대 종(겁 20·30·40) {:.1}%/{:.1}%, 겁 많은 종(80) {:.1}%/{:.1}%",
        groups[0][0] / counts[0],
        groups[0][1] / counts[0],
        groups[1][0] / counts[1],
        groups[1][1] / counts[1]
    );
}
