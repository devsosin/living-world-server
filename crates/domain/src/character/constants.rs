//! 캐릭터 성장 고정 값 (밸런스 가설). 직업 표는 시드 `classes.json` 이 가진다 (`growth`).

/// 레벨 상한 (D-132 D). 포인트 지급은 "레벨 상승 수"로 계산하므로 상한은 이 상수 한 곳이다.
pub const MAX_LEVEL: u32 = 999;

/// 경험치 곡선의 2차 항 계수 (D-141): 레벨 N 의 시작 경험치 = `EXP_STEP × m² + floor(max(0, m − EXP_CUBIC_FREE_STEPS)³ × EXP_CUBIC_NUMERATOR ÷ EXP_CUBIC_DIVISOR)`, `m = N − 1`.
pub const EXP_STEP: u64 = 50;

/// 3차 항이 붙지 않는 앞쪽 단계 수 (m ≤ 9, 곧 Lv10 까지는 순수 2차 곡선).
pub const EXP_CUBIC_FREE_STEPS: u64 = 9;

/// 3차 항의 분자 (D-141).
pub const EXP_CUBIC_NUMERATOR: u64 = 5;

/// 3차 항의 분모 (D-141).
pub const EXP_CUBIC_DIVISOR: u64 = 6;

/// 레벨업 하나가 주는 스탯 포인트 (D-132 D: 레벨당 1).
pub const POINTS_PER_LEVEL: u32 = 1;

/// 캐릭터 스태미나 기본 최대치 (가설, 능력치·장비로 늘리는 규칙은 아직 없다).
pub const BASE_STAMINA_MAX: u32 = 100;
