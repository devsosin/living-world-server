//! 통솔 수치. 모두 밸런스 가설이다 (design/34 H-2 "소유자 결정 D-162", 시뮬레이션으로 보정).

/// 갱신 계수 α: `Δ = α × w × (T − 통솔)`.
pub const ALPHA: f64 = 0.02;
/// 한 전투 변화량 한계 (크기).
pub const STEP_LIMIT: f64 = 1.5;
/// 게임 하루 올림·내림 각각의 합 상한 (크기).
pub const DAILY_CAP: f64 = 10.0;
/// 자기보다 이만큼 이상 높은 적에게 지면 내림을 절반으로 한다 (레벨 차).
pub const HARD_FOE_LEVEL_GAP: i64 = 3;

/// 성과 점수 비중: 피해 비율·손실·결과.
pub const WEIGHT_DAMAGE: f64 = 0.55;
pub const WEIGHT_LOSS: f64 = 0.25;
pub const WEIGHT_RESULT: f64 = 0.20;
/// 피해 비율 점수 `clamp((r − 0.3) ÷ 0.6)` 의 시작과 폭.
pub const RATIO_FLOOR: f64 = 0.3;
pub const RATIO_SPAN: f64 = 0.6;
/// 결과 점수: 승리 1.0, 도주 0.3, 패배 0.
pub const RESULT_FLED: f64 = 0.3;
/// 목표값 `T = 100 × clamp((p − 0.3) ÷ 0.6)` 의 시작과 폭.
pub const TARGET_FLOOR: f64 = 0.3;
pub const TARGET_SPAN: f64 = 0.6;

/// 유닛 수 보정 `min(1, 0.25 + 0.25 × (n − 1))`.
pub const UNIT_COUNT_BASE: f64 = 0.25;
pub const UNIT_COUNT_STEP: f64 = 0.25;
/// 신선도 `1 ÷ (1 + 0.15 × c)` 와 그 하한.
pub const FRESHNESS_STEP: f64 = 0.15;
pub const FRESHNESS_FLOOR: f64 = 0.25;
/// 이 틱보다 짧게 끝난 전투의 길이 가중.
pub const SHORT_BATTLE_TICKS: u32 = 10;
pub const SHORT_BATTLE_WEIGHT: f64 = 0.25;

/// 레벨 차 배수 `f(d)` (design/34 F 절): `d ≥ 0` 이면 `min(1.5, 1 + 0.05d)`, `d < 0` 이면 `max(0.1, 1 + 0.1d)`.
pub const LEVEL_FACTOR_UP_STEP: f64 = 0.05;
pub const LEVEL_FACTOR_UP_MAX: f64 = 1.5;
pub const LEVEL_FACTOR_DOWN_STEP: f64 = 0.1;
pub const LEVEL_FACTOR_DOWN_MIN: f64 = 0.1;

/// 거친 단계 수 (0~4)와 경계 폭, 경계에서 단계가 바뀌려면 더 넘어야 하는 값.
pub const TIER_COUNT: u8 = 5;
pub const TIER_WIDTH: f64 = 20.0;
pub const TIER_HYSTERESIS: f64 = 2.0;

/// 종류별 전투력 최대 보너스 (천분율): 용병·사병 +6%, 포획 몬스터·펫 +12%, 소환수·언데드 +15%.
pub const POWER_HIRED_PERMILLE: f64 = 60.0;
pub const POWER_TAMED_PERMILLE: f64 = 120.0;
pub const POWER_SUMMONED_PERMILLE: f64 = 150.0;
/// 한 유닛의 전투력 배수 합산 상한 (천분율 보너스, 1.15 배).
pub const COMBAT_POWER_CAP_PERMILLE: u32 = 150;

/// 용병·사병: 일일 정산 사기 회복 `+5 × (1 + 0.5 λs)`, 패배 사기 하락 `−10 × (1 − 0.3 λs)`.
pub const UPKEEP_GAIN_BONUS: f64 = 0.5;
pub const DEFEAT_LOSS_RELIEF: f64 = 0.3;
/// 아군 도주 보정 `1.3 − k × λs`: 용병·사병 k = 0.6 (0.7~1.3), 포획 몬스터·펫 k = 0.8 (0.5~1.3).
pub const FLEE_BASE: f64 = 1.3;
pub const FLEE_RELIEF_HIRED: f64 = 0.6;
pub const FLEE_RELIEF_TAMED: f64 = 0.8;
/// 포획 몬스터·펫: 유대감 상승 `+20% × λs`.
pub const BOND_BONUS: f64 = 0.2;
/// 소환수·언데드: 동시 소환 상한 +1/+2/+3 이 되는 `λs`.
pub const SUMMON_CAP_STEPS: [f64; 3] = [0.2, 0.6, 0.9];
