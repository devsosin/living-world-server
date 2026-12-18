//! 숨은 단련치 반영(design/35 D-154 A, 규칙 21)의 균형 측정: 같은 캐릭터가 숨은 점수 0 일 때와 만점(40점 = 힘 +10)일 때
//! 같은 적과 싸운 승률 차. 목표는 Lv20 에서 +8%p 이내, Lv100 에서 +2%p 이내다 (소유자 결정 D-154 A, 가설 수치).
//! 표 출력: `cargo test -p living-world-rules hidden_balance -- --ignored --nocapture`.
//! 적은 "숨은 점수 0 인 영웅과 대등한 상대"(승률이 가장 민감한 구간)를 중심으로 강도를 훑는다.

use living_world_domain::attributes::Attributes;
use living_world_domain::character::{Character, HiddenProgress, ProficiencyBonus};
use living_world_domain::stats::{BaseStats, StatId};
use living_world_domain::world::static_world;

use super::fixtures::*;
use crate::battle::*;
use crate::tests::character_at;

const BATTLES: u64 = 400;
/// 적 강도 배율(%): 영웅보다 약한 쪽부터 센 쪽까지 훑는다.
const FOE_SCALES: [u64; 9] = [60, 70, 80, 90, 100, 110, 120, 140, 170];
const LEVELS: [u32; 4] = [5, 20, 50, 100];

fn hero(level: u32, hidden_points: u32) -> Character {
    let mut hero = character_at("a");
    hero.level = level;
    let points = level - 1;
    // 권장 빌드: 포인트를 네 스탯에 고르게 (맨손, 주 스탯 = 힘).
    hero.allocated = BaseStats {
        strength: points / 4,
        vitality: points / 4,
        agility: points / 4,
        intellect: points / 4,
    };
    if hidden_points > 0 {
        hero.hidden.push(HiddenProgress {
            stage: "kingdom".into(),
            stat: StatId::Str,
            points: hidden_points,
            hits: 0,
            day: 0,
            day_points: 0,
        });
    }
    hero
}

/// 기준 몬스터: 같은 레벨에서 플레이어 직업 표 값의 70~90% 선의 단순 몬스터 (`stat_balance` 와 같은 식).
fn standard_foe(level: u32) -> Attributes {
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

/// 스윕용 적: 레벨 N 영웅(권장 빌드)의 능력치에 `scale`% 를 곱한 것.
fn foe(level: u32, scale: u64) -> Attributes {
    let items = static_world().unwrap().items;
    let base = hero(level, 0).effective_stats(&items, ProficiencyBonus::default());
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

/// 승률(%): 같은 시드·같은 적으로 `BATTLES` 번.
fn win_rate(hero: &Character, scale: u64) -> f64 {
    win_rate_against(hero, foe(hero.level, scale))
}

/// 승률(%): 같은 시드·같은 적(`enemy`)으로 `BATTLES` 번.
fn win_rate_against(hero: &Character, enemy: Attributes) -> f64 {
    let items = static_world().unwrap().items;
    let stats = hero.effective_stats(&items, ProficiencyBonus::default());
    let wins = (0..BATTLES)
        .filter(|&seed| {
            let parts = vec![
                participant(1, Side::Allied, true, stats),
                participant(100, Side::Hostile, false, enemy),
            ];
            let (state, _) = run(BattleSetup::new(BattleId(seed), seed, parts));
            matches!(state.outcome, Some(BattleOutcome::Victory(_)))
        })
        .count();
    100.0 * wins as f64 / BATTLES as f64
}

/// 기준 몬스터와 싸운 승률 차 (만점 − 0점, %p).
fn standard_gap(level: u32) -> f64 {
    win_rate_against(&hero(level, 40), standard_foe(level))
        - win_rate_against(&hero(level, 0), standard_foe(level))
}

#[test]
#[ignore = "수치 표 출력용"]
fn hidden_balance_table() {
    println!("기준 몬스터(레벨|0점|만점|차): 레벨마다 한 줄");
    for level in LEVELS {
        let (zero, full) = (
            win_rate_against(&hero(level, 0), standard_foe(level)),
            win_rate_against(&hero(level, 40), standard_foe(level)),
        );
        println!("{level}|{zero:.1}|{full:.1}|{:+.1}", full - zero);
    }
    println!("대등한 적 스윕(레벨|적 강도%|점수 0 승률%|만점 승률%|차 %p)");
    for level in LEVELS {
        for scale in FOE_SCALES {
            let (zero, full) = (
                win_rate(&hero(level, 0), scale),
                win_rate(&hero(level, 40), scale),
            );
            println!("{level}|{scale}|{zero:.1}|{full:.1}|{:+.1}", full - zero);
        }
    }
}

/// 숨은 힘 보너스 `bonus`(스탯 점)를 가진 영웅과 0 인 영웅의 기준 몬스터 승률 차 (환산 비율 후보 비교용).
fn bonus_gap(level: u32, bonus: u32) -> f64 {
    let mut boosted = hero(level, 0);
    boosted.allocated.strength += bonus;
    win_rate_against(&boosted, standard_foe(level))
        - win_rate_against(&hero(level, 0), standard_foe(level))
}

#[test]
#[ignore = "환산 비율 후보 표 출력용"]
fn hidden_balance_ratio_candidates() {
    println!("힘 보너스(= 40점 × 환산 비율)별 기준 몬스터 승률 차 %p: 레벨|+2|+3|+5|+10");
    for level in [5, 20, 50, 100] {
        let row: Vec<String> = [2, 3, 5, 10]
            .into_iter()
            .map(|bonus| format!("{:+.1}", bonus_gap(level, bonus)))
            .collect();
        println!("{level}|{}", row.join("|"));
    }
}

#[test]
#[cfg_attr(not(feature = "slow"), ignore = "slow: cargo test --features slow")]
fn a_full_hidden_score_never_lowers_the_win_rate_against_the_standard_monster() {
    // 목표(Lv20 +8%p·Lv100 +2%p) 대비 실제 차는 `hidden_balance_table` 로 읽는다 (환산 0.25 는 목표 밖, PR 에 보고).
    for level in [5, 20] {
        assert!(standard_gap(level) >= 0.0, "Lv{level}");
    }
}
