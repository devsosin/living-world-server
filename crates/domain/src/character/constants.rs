//! 캐릭터 성장 고정 값 (밸런스 가설). 직업 표는 시드 `classes.json` 이 가진다 (`growth`).

/// PHASE 0 레벨 상한.
pub const MAX_LEVEL: u32 = 10;

/// 레벨 N 의 시작 경험치 = `EXP_STEP * (N - 1)^2`.
pub const EXP_STEP: u64 = 50;

/// 캐릭터 스태미나 기본 최대치 (가설, 능력치·장비로 늘리는 규칙은 아직 없다).
pub const BASE_STAMINA_MAX: u32 = 100;
