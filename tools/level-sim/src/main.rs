//! 레벨 999 곡선 균형 시뮬레이션 (#367, D-141). 현재 규칙·시드로 계산만 하고 상태를 바꾸지 않는다.
//! 사용: `cargo run -p level-sim` → 마크다운 보고서를 표준 출력으로 낸다.
//!
//! 두 부분: (1) 경험치 페이싱 — 레벨 비용과 전투 경험치 시나리오로 전투 수·시간, (2) 스탯 성장 대 상한 —
//! 직업 5종 × 배분(권장·분산·극단) 의 능력치와 상한 도달 레벨.

use living_world_domain::character::{ClassKind, MAX_LEVEL, exp_for_level};
use living_world_domain::stats::{
    BaseStats, MAX_ATTACK_SPEED, MAX_CRIT_BASIS_POINTS, MAX_MOVE_SPEED, StatId,
    attack_speed_percent, crit_basis_points, derive, move_speed_percent,
};
use living_world_domain::world::static_world;

/// 점검할 레벨.
const CHECKPOINTS: [u32; 6] = [10, 50, 100, 300, 500, 999];
/// 한 전투의 게임 시간 가정 (분, 이슈 #367 가설).
const MINUTES_PER_BATTLE: u64 = 2;
/// 수련으로 얻는 스탯 상한 (스탯당, `STAT_TRAINING_CAP`).
const TRAINING_CAP: u32 = 8;
/// 이 시뮬레이션이 보는 현재 몬스터 레벨 상한 (깊이 가산 중심 +4, 던전 권장 레벨 최대 9).
const FOE_LEVEL_CAP: u32 = 13;

/// 전투 한 번의 경험치 시나리오 (시드 `species.json` 의 값, 깊이 배수·우두머리 배수 반영).
struct Pace {
    name: &'static str,
    xp: u64,
}

#[derive(Clone, Copy)]
enum Build {
    Recommended(StatId),
    Spread,
    Only(StatId),
}

fn main() {
    pacing();
    growth();
}

/// 경험치 페이싱 보고.
fn pacing() {
    let paces = [
        Pace {
            name: "늑대 1마리, 가장자리",
            xp: 30,
        },
        Pace {
            name: "멧돼지 무리 12마리(우두머리 1), 중심 (낙관)",
            xp: 11 * 70 + 140,
        },
        Pace {
            name: "보스 오크 대장, 중심 배수 (낙관)",
            xp: 2_200,
        },
    ];
    println!("# 레벨 999 곡선 균형 시뮬레이션\n");
    println!("## 경험치 페이싱\n");
    println!(
        "- 가정: 전투당 {MINUTES_PER_BATTLE}분. 처치 경험치는 종 고정값(`exp_reward`)이고 플레이어 레벨로 늘지 않는다."
    );
    println!(
        "- 현재 몬스터 레벨은 최대 {FOE_LEVEL_CAP} (성장표가 있는 종은 늑대·멧돼지뿐, 나머지는 1).\n"
    );
    for pace in &paces {
        println!("### 시나리오: {} (전투당 {} 경험치)\n", pace.name, pace.xp);
        for &level in &CHECKPOINTS {
            let start = exp_for_level(level);
            let cost = exp_for_level((level + 1).min(MAX_LEVEL)) - start;
            let to_here = start.div_ceil(pace.xp);
            println!(
                "- Lv{level}: 시작 경험치 {start}, 다음 레벨 비용 {cost} → 레벨당 {} 전투, 누적 {to_here} 전투 ({} 시간)",
                cost.div_ceil(pace.xp),
                to_here * MINUTES_PER_BATTLE / 60
            );
        }
        let total = exp_for_level(MAX_LEVEL).div_ceil(pace.xp);
        println!(
            "- Lv{MAX_LEVEL}: 누적 {total} 전투 ({} 시간)\n",
            total * MINUTES_PER_BATTLE / 60
        );
    }
    let reference = 6 * u64::from(FOE_LEVEL_CAP) + 6;
    println!(
        "- 참고: 이슈 가정(처치 경험치 `6×레벨+6`)을 현재 몬스터 최대 레벨에 적용하면 {reference} 로, 위 시나리오 안이다.\n"
    );
}

/// 스탯 성장 대 상한 보고.
fn growth() {
    println!("## 스탯 성장 대 상한\n");
    println!(
        "스탯 합계 = 직업 기본 + 자동 성장(1/1000, 버림) + 레벨당 1포인트 배분 + 수련(스탯당 최대 {TRAINING_CAP}). 장비 제외, 맨손(주 스탯 = 힘).\n"
    );
    println!(
        "상한: 치명타 {MAX_CRIT_BASIS_POINTS}(1/100 %p, 점근 4000), 이동 속도 {MAX_MOVE_SPEED}%, 공격 속도 {MAX_ATTACK_SPEED}%.\n"
    );
    let world = static_world().expect("정적 데이터");
    for class in world.classes.iter().filter(|c| c.kind == ClassKind::Basic) {
        let (Some(base), Some(growth), Some(recommended)) =
            (class.base, class.growth, class.recommended_stat)
        else {
            continue;
        };
        println!(
            "### {} ({:?}, 권장 {:?})\n",
            class.name, class.id, recommended
        );
        for (label, builds) in [
            ("권장", Build::Recommended(recommended)),
            ("분산", Build::Spread),
            ("극단(민첩)", Build::Only(StatId::Agi)),
        ] {
            println!("- 배분 {label}:");
            for &level in &CHECKPOINTS {
                let stats = totals(base, growth, level, builds);
                let attrs = derive(stats, None);
                let crit = crit_basis_points(stats.agility);
                println!(
                    "  - Lv{level}: STR {} VIT {} AGI {} INT {} → HP {} 공격 {} 방어 {} 회피 {}, 치명타 {crit}, 이동 {}%, 공격속도 {}%",
                    stats.strength,
                    stats.vitality,
                    stats.agility,
                    stats.intellect,
                    attrs.max_hp,
                    attrs.attack,
                    attrs.defense,
                    attrs.evasion,
                    move_speed_percent(stats.agility),
                    attack_speed_percent(stats.agility, 0)
                );
            }
        }
        println!();
    }
    println!("## 상한과 전투 상호작용\n");
    println!(
        "- 치명타 점근은 4000 이라 하드 상한 {MAX_CRIT_BASIS_POINTS} 는 스탯만으로 닿지 않는다 (단련 보정으로만 닿는다). 이동 속도는 점근 125 이고 Lv999 에서 124 다."
    );
    println!(
        "- 공격 속도는 민첩 부분의 점근이 +20 이라 숙련 없이는 119~120 에서 멈추고, 상한 125 는 무기 숙련이 있어야 닿는다."
    );
    println!(
        "- 몬스터 최대 공격 34(오크 대장), 최대 HP 520, 성장표 종의 레벨은 최대 {FOE_LEVEL_CAP}. 플레이어 방어 (STR+VIT)/3 가 34 를 넘으면 피해는 공격의 20% 바닥에 닿는다 (전사 권장 배분 약 Lv15)."
    );
    println!(
        "- 플레이어 공격이 520 을 넘으면(전사 권장 약 Lv250, 레벨 300 에서 615) 가장 강한 몬스터도 한 방이다."
    );
    println!(
        "- 명중식은 `0.75 + 0.5×(명중−회피)/(명중+회피+20)` 이라 회피가 아무리 커도 피격 확률은 25% 에서 멈춘다 (하한 5% 에 닿지 않는다). 반대로 명중이 몬스터 회피(최대 7)를 크게 넘으면 95% 상한이다."
    );
}

fn totals(base: BaseStats, growth: BaseStats, level: u32, build: Build) -> BaseStats {
    let points = level - 1;
    let mut stats = base.grown_milli(growth, points);
    match build {
        Build::Recommended(stat) | Build::Only(stat) => stats = stats.with_added(stat, points),
        Build::Spread => {
            let each = points / 4;
            for stat in [StatId::Str, StatId::Vit, StatId::Agi, StatId::Int] {
                stats = stats.with_added(stat, each);
            }
            stats = stats.with_added(StatId::Str, points - each * 4);
        }
    }
    for stat in [StatId::Str, StatId::Vit, StatId::Agi, StatId::Int] {
        stats = stats.with_added(stat, TRAINING_CAP);
    }
    stats
}
