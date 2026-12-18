//! 통솔 균형 측정 (D-162, #443, #354 하니스와 같은 방식): 지휘 상한을 가득 채운 부대의 통솔 만점(100)과 0점 승률 차 (목표 +8~10%p), 그리고
//! 오르는 속도(좋은 부대가 50·80 에 닿는 게임 날수). 값은 가설이라 표를 PR 에 적는다.
//! 표 출력: `LEADERSHIP_TABLES=1 cargo test --release -p living-world-rules leadership_ -- --ignored --nocapture`.

use std::env::var_os;

use living_world_domain::EntityId;
use living_world_domain::attributes::Attributes;
use living_world_domain::character::Leadership;
use living_world_domain::unit::Tactic;

use super::fixtures::*;
use crate::battle::*;
use crate::leadership::{
    BattleDigest, BattleResult, CommandKind, apply_battle, apply_power, flee_scale, led_scale,
    power_bonus_permille,
};

const BATTLES: u64 = 300;
/// 레벨 10 의 지휘 상한 (`slot_cap`).
const CAP: usize = 11;
/// 적 강도 배율(%): 부대보다 약한 쪽부터 센 쪽까지.
const FOE_SCALES: [u64; 7] = [70, 80, 90, 100, 110, 120, 140];
/// 적 마릿수: 아군(플레이어 + 지휘 상한 가득)과 같은 수, 더 많은 수.
const FOE_COUNTS: [u64; 2] = [CAP as u64 + 1, CAP as u64 + 5];
/// 용병·사병 라인 평균 겁 (검 30·방패 20·척후 50·마법 60), 포획 몬스터는 종 값 (늑대 급).
const HIRED_TIMIDITY: u32 = 40;
const TAMED_TIMIDITY: u32 = 40;
const ARMY_MORALE: u32 = 60;

/// 부대 구성: 용병만, 포획 몬스터만, 반반.
#[derive(Clone, Copy)]
enum Mix {
    Hired,
    Tamed,
    Half,
}

impl Mix {
    fn kind(self, index: usize) -> CommandKind {
        match self {
            Mix::Hired => CommandKind::Hired,
            Mix::Tamed => CommandKind::Tamed,
            Mix::Half if index.is_multiple_of(2) => CommandKind::Hired,
            Mix::Half => CommandKind::Tamed,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Mix::Hired => "용병·사병",
            Mix::Tamed => "포획 몬스터",
            Mix::Half => "반반",
        }
    }
}

/// 표는 전투를 수만 번 돌려 디버그 빌드에서 오래 걸린다 (`verify.sh` 의 `--ignored` 단계가 느려지지 않게): 환경 변수 `LEADERSHIP_TABLES` 가 있을 때만 돌린다.
fn heavy_run() -> bool {
    var_os("LEADERSHIP_TABLES").is_some()
}

/// 레벨 10 모험가 (플레이어).
fn hero() -> Attributes {
    Attributes {
        max_hp: 160,
        max_mp: 60,
        attack: 26,
        defense: 13,
        accuracy: 14,
        evasion: 12,
    }
}

/// 부대 유닛: 플레이어의 약 70%.
fn unit_stats() -> Attributes {
    Attributes {
        max_hp: 110,
        max_mp: 0,
        attack: 18,
        defense: 9,
        accuracy: 10,
        evasion: 8,
    }
}

fn foe(scale: u64) -> Attributes {
    let base = unit_stats();
    let pct = |value: u32| u32::try_from(u64::from(value) * scale / 100).unwrap_or(u32::MAX);
    Attributes {
        max_hp: pct(base.max_hp),
        max_mp: 0,
        attack: pct(base.attack),
        defense: pct(base.defense),
        accuracy: pct(base.accuracy),
        evasion: pct(base.evasion),
    }
}

/// 통솔 값 `value`(0~100)인 부대로 `seed` 전투를 한 번 돌려 승리 여부를 낸다.
fn won(mix: Mix, value: f64, scale: u64, foes: u64, seed: u64) -> bool {
    let led = led_scale(value, CAP, CAP);
    let mut parts = vec![participant(1, Side::Allied, true, hero())];
    let mut setup_temper = Vec::new();
    let mut flee = Vec::new();
    for index in 0..CAP {
        let id = 10 + index as u64;
        let kind = mix.kind(index);
        let bonus = power_bonus_permille(kind, led);
        let mut stats = unit_stats();
        stats.attack = apply_power(stats.attack, bonus);
        stats.defense = apply_power(stats.defense, bonus);
        stats.accuracy = apply_power(stats.accuracy, bonus);
        let mut unit = participant(id, Side::Allied, false, stats);
        unit.tactic = Tactic::default();
        parts.push(unit);
        setup_temper.push((
            EntityId(id),
            Temper {
                timidity: if kind == CommandKind::Hired {
                    HIRED_TIMIDITY
                } else {
                    TAMED_TIMIDITY
                },
                provoked: false,
            },
        ));
        flee.push((EntityId(id), flee_scale(kind, led)));
    }
    for index in 0..foes {
        parts.push(participant(100 + index, Side::Hostile, false, foe(scale)));
    }
    let mut setup = BattleSetup::new(BattleId(seed), seed, parts);
    setup.unit_temper = setup_temper;
    setup.army_morale = Some(ARMY_MORALE);
    setup.unit_leadership_flee = flee;
    let (state, _) = run(setup);
    matches!(state.outcome, Some(BattleOutcome::Victory(_)))
}

fn win_rate(mix: Mix, value: f64, scale: u64, foes: u64) -> f64 {
    let wins = (0..BATTLES)
        .filter(|&seed| won(mix, value, scale, foes, seed))
        .count();
    100.0 * wins as f64 / BATTLES as f64
}

/// 통솔 100 과 0 의 승률 차 (%p).
fn gap(mix: Mix, scale: u64, foes: u64) -> f64 {
    win_rate(mix, 100.0, scale, foes) - win_rate(mix, 0.0, scale, foes)
}

#[test]
#[ignore = "수치 표 출력용"]
fn leadership_balance_table() {
    if !heavy_run() {
        return;
    }
    println!("구성|적 마릿수|적 강도%|0점 승률%|만점 승률%|차 %p");
    for mix in [Mix::Hired, Mix::Tamed, Mix::Half] {
        for foes in FOE_COUNTS {
            for scale in FOE_SCALES {
                let (zero, full) = (
                    win_rate(mix, 0.0, scale, foes),
                    win_rate(mix, 100.0, scale, foes),
                );
                println!(
                    "{}|{foes}|{scale}|{zero:.1}|{full:.1}|{:+.1}",
                    mix.name(),
                    full - zero
                );
            }
        }
    }
}

/// 요약: 구성·적 마릿수마다 적 강도를 촘촘히 훑어 승률 차의 평균·최대와, 0점 승률이 50% 에 가장 가까운 "대등" 지점의 차를 낸다.
#[test]
#[ignore = "수치 표 출력용"]
fn leadership_balance_summary() {
    if !heavy_run() {
        return;
    }
    println!("구성|적 마릿수|평균 차 %p|최대 차 %p(강도%)|대등 지점 차 %p(강도%, 0점 승률%)");
    for mix in [Mix::Hired, Mix::Tamed, Mix::Half] {
        for foes in FOE_COUNTS {
            let rows: Vec<(u64, f64, f64)> = (80..=140u64)
                .step_by(2)
                .map(|scale| {
                    (
                        scale,
                        win_rate(mix, 0.0, scale, foes),
                        win_rate(mix, 100.0, scale, foes),
                    )
                })
                .collect();
            let gaps: Vec<f64> = rows.iter().map(|(_, zero, full)| full - zero).collect();
            let mean = gaps.iter().sum::<f64>() / gaps.len() as f64;
            let (best_scale, best) = rows
                .iter()
                .map(|(scale, zero, full)| (*scale, full - zero))
                .fold((0, f64::MIN), |a, b| if b.1 > a.1 { b } else { a });
            let even = rows
                .iter()
                .min_by(|a, b| (a.1 - 50.0).abs().total_cmp(&(b.1 - 50.0).abs()))
                .unwrap();
            println!(
                "{}|{foes}|{mean:+.1}|{best:+.1}({best_scale})|{:+.1}({}, {:.1})",
                mix.name(),
                even.2 - even.1,
                even.0,
                even.1
            );
        }
    }
}

/// 좋은 부대(전투마다 크게 이김)가 하루 `per_day` 번 싸울 때 50·80 에 닿는 게임 날수 (닿지 못하면 `None`).
fn days_to(per_day: u32, goal: f64, units: u32, damage: (u64, u64)) -> Option<u32> {
    let mut state = Leadership::default();
    let mut key = 0u64;
    for day in 0..400u64 {
        for _ in 0..per_day {
            key += 1;
            let digest = BattleDigest {
                damage_dealt: damage.0,
                damage_taken: damage.1,
                units,
                downed: 0,
                result: BattleResult::Victory,
                enemy_level: 10,
                player_level: 10,
                ticks: 40,
                // 같은 레벨의 서로 다른 몬스터 여러 종을 번갈아 만난다 (반복 방지 완화).
                enemy_key: key % 6,
                day,
            };
            apply_battle(&mut state, &digest);
            if state.value >= goal {
                return Some(day as u32 + 1);
            }
        }
    }
    None
}

#[test]
#[ignore = "수치 표 출력용"]
fn leadership_progress_table() {
    println!("하루 전투 수|유닛 수|피해 비율|50 도달 일|80 도달 일");
    for per_day in [8u32, 30, 120] {
        for units in [1u32, 4, 8] {
            for damage in [(800u64, 200u64), (650, 350)] {
                let ratio = damage.0 as f64 / (damage.0 + damage.1) as f64;
                let fmt = |days: Option<u32>| days.map_or("-".to_owned(), |d| d.to_string());
                println!(
                    "{per_day}|{units}|{ratio:.2}|{}|{}",
                    fmt(days_to(per_day, 50.0, units, damage)),
                    fmt(days_to(per_day, 80.0, units, damage))
                );
            }
        }
    }
}

#[test]
#[cfg_attr(not(feature = "slow"), ignore = "slow: cargo test --features slow")]
fn full_leadership_never_lowers_the_win_rate_of_a_full_army() {
    // 목표(+8~10%p)와 실제 차는 `leadership_balance_table` 로 읽는다. 여기서는 방향만 본다.
    assert!(gap(Mix::Half, 110, CAP as u64 + 1) >= 0.0);
}
