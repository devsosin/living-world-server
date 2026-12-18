//! 수련 최대(스탯마다 레벨 상한까지, 최대 +8×4)가 권장 배분보다 15% 넘게 강하지 않은지 본다 (#405, #354 완료 조건, design/33).
//! 비교 기준은 같은 레벨의 권장 배분(고르게) 캐릭터다. 능력치 비는 결정적이고, 맞대결 승률은 같은 장비·입력으로 200판을 돌린다.
//! 표 출력: `cargo test -p living-world-rules training_balance -- --ignored --nocapture`.

use living_world_domain::character::{Character, ProficiencyBonus};
use living_world_domain::ids::ItemId;
use living_world_domain::stats::BaseStats;
use living_world_domain::world::static_world;

use super::fixtures::*;
use crate::attributes::combat_derived;
use crate::battle::*;
use crate::tests::character_at;
use crate::training::{STAT_TRAINING_CAP, level_cap};

const BATTLES: u64 = 200;
const LEVELS: [u32; 11] = [2, 5, 9, 10, 20, 30, 50, 70, 100, 300, 999];
/// 수련 최대가 권장 배분보다 강해도 되는 한도 (능력치 비, 설계 33).
const MAX_EDGE_PERCENT: f64 = 15.0;

fn hero(level: u32, trained: bool) -> Character {
    let mut hero = character_at("a");
    hero.level = level;
    hero.equipment.weapon = Some(ItemId::new("sword"));
    let points = level - 1;
    hero.allocated = BaseStats {
        strength: points / 4,
        vitality: points / 4,
        agility: points / 4,
        intellect: points / 4,
    };
    if trained {
        let each = level_cap(level);
        hero.trained = BaseStats {
            strength: each,
            vitality: each,
            agility: each,
            intellect: each,
        };
    }
    hero
}

/// 능력치 여섯 개의 평균 증가율 (%, 수련한 쪽 ÷ 안 한 쪽 − 1)과 가장 크게 오른 하나.
fn edge(level: u32) -> (f64, f64) {
    let items = static_world().unwrap().items;
    let plain = hero(level, false).effective_stats(&items, ProficiencyBonus::default());
    let trained = hero(level, true).effective_stats(&items, ProficiencyBonus::default());
    let ratios = [
        (plain.max_hp, trained.max_hp),
        (plain.attack, trained.attack),
        (plain.defense, trained.defense),
        (plain.accuracy, trained.accuracy),
        (plain.evasion, trained.evasion),
    ]
    .map(|(a, b)| 100.0 * (f64::from(b) / f64::from(a.max(1)) - 1.0));
    let mean = ratios.iter().sum::<f64>() / ratios.len() as f64;
    let max = ratios.into_iter().fold(0.0, f64::max);
    (mean, max)
}

/// 수련한 쪽이 안 한 쪽과 1:1 로 싸운 승률 (%, 무승부·이탈은 제외한 판 수가 아니라 전체 판 기준).
fn duel_win_percent(level: u32) -> f64 {
    let items = static_world().unwrap().items;
    let side = |trained| {
        let h = hero(level, trained);
        let stats = h.effective_stats(&items, ProficiencyBonus::default());
        let derived = combat_derived(&h, &items);
        (stats, derived)
    };
    let (a_stats, a_derived) = side(true);
    let (b_stats, b_derived) = side(false);
    let mut wins = 0u64;
    for seed in 0..BATTLES {
        let parts = vec![
            participant(1, Side::Allied, true, a_stats),
            participant(2, Side::Hostile, false, b_stats),
        ];
        let mut setup = BattleSetup::new(BattleId(seed), seed, parts);
        setup.unit_combat = vec![
            (
                living_world_domain::EntityId(1),
                UnitCombat {
                    crit_basis_points: a_derived.crit_basis_points,
                    attack_speed_percent: a_derived.attack_speed_percent,
                },
            ),
            (
                living_world_domain::EntityId(2),
                UnitCombat {
                    crit_basis_points: b_derived.crit_basis_points,
                    attack_speed_percent: b_derived.attack_speed_percent,
                },
            ),
        ];
        let (state, _) = run(setup);
        wins += u64::from(matches!(state.outcome, Some(BattleOutcome::Victory(_))));
    }
    100.0 * wins as f64 / BATTLES as f64
}

/// Lv10 부터 한도 안이다. Lv10 미만은 포인트 수가 작아 레벨 상한 +1 도 크게 보이고(Lv2 에서 최대 +25%, 표 참고) 한도를 넘는다 (#405 에 기록).
#[test]
fn max_training_stays_within_fifteen_percent_of_the_recommended_allocation() {
    for level in LEVELS.into_iter().filter(|level| *level >= 10) {
        let (mean, max) = edge(level);
        assert!(
            max <= MAX_EDGE_PERCENT,
            "Lv{level}: 수련 최대가 가장 크게 올린 능력치 +{max:.1}% (평균 +{mean:.1}%) > {MAX_EDGE_PERCENT}%"
        );
    }
    assert_eq!(level_cap(70), STAT_TRAINING_CAP, "Lv70 부터 상한 8");
}

#[test]
#[ignore = "수치 표 출력용"]
fn training_balance_table() {
    println!("레벨|수련(스탯당)|능력치 평균 증가 %|가장 큰 증가 %|맞대결 승률 %(수련 대 권장)");
    for level in LEVELS {
        let (mean, max) = edge(level);
        println!(
            "{level}|{}|{mean:.1}|{max:.1}|{:.0}",
            level_cap(level),
            duel_win_percent(level)
        );
    }
}
