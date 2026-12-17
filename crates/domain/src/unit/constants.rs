//! 부대 고정 값.

/// 지휘 슬롯의 기본 칸 수 (레벨 1~2, 옛 저장본). 레벨이 오르면 `slot_cap` 이 늘린다 (D-034 A).
pub const ARMY_SLOT_LIMIT: usize = 8;

/// 지휘 슬롯 상한의 천장 (D-034 A).
pub const ARMY_SLOT_MAX: usize = 12;

/// 이 레벨이 오를 때마다 슬롯이 한 칸 는다 (`8 + 레벨 ÷ 3`).
pub const ARMY_SLOT_LEVELS_PER_SLOT: u32 = 3;

/// 포획 직후·옛 저장본의 유대감.
pub const DEFAULT_BOND: u32 = 20;

/// 유닛 사기의 시작값과 읽는 쪽 기본값 (옛 저장본 포함, design/24).
pub const DEFAULT_MORALE: u32 = 70;

/// 유닛 사기 범위 (0~100).
pub const MORALE_MAX: u32 = 100;

/// 보류 목록 상한 (SRV-20): 넘으면 가장 오래된 개체부터 자동 방생한다.
pub const PENDING_LIMIT: usize = 3;

/// 희귀도별(일반·희귀·영웅·전설) 스탯 총량 상한 비율 (%): 같은 레벨 플레이어 권장 배분 총량 대비 (D-139).
pub const RARITY_CAP_PERCENT: [u64; 4] = [70, 80, 90, 100];

/// 희귀도별 자동 성장 배율 (%): ×1.0/1.25/1.5/2.0 (design/33).
pub const RARITY_GROWTH_PERCENT: [u64; 4] = [100, 125, 150, 200];

/// 희귀도별 레벨당 배분 포인트율 (1/1000): 0.5/0.75/1.0/1.25. 누적해 정수 포인트만 지급한다.
pub const RARITY_POINT_PERMILLE: [u64; 4] = [500, 750, 1000, 1250];

/// 희귀도별 용병 계약금·일급 배율 (%): ×1/1.6/2.5/4.
pub const RARITY_PRICE_PERCENT: [u64; 4] = [100, 160, 250, 400];

/// 용병 고용 때 희귀도가 나올 확률 (1/1000, 합 1000): 75/20/4.5/0.5%.
pub const RECRUIT_RARITY_PERMILLE: [u64; 4] = [750, 200, 45, 5];

/// 희귀도별 승급 가능한 최종 직업 단계: 일반 2, 그 밖은 3 (design/33, D-139 B).
pub const RARITY_MAX_TIER: [u32; 4] = [2, 3, 3, 3];

/// 직업 단계의 상한 (1~3).
pub const JOB_TIER_MAX: u32 = 3;

/// 승급 순간 필요한 사기 (D-147).
pub const PROMOTE_MIN_MORALE: u32 = 60;

/// 승급 전 이 게임 일수 동안 급여 체불·굶음이 없어야 한다 (D-147).
pub const PROMOTE_LAPSE_FREE_DAYS: u64 = 7;

/// 용병·병사 직업 라인별 겁 (D-158 A, 가설): 검·방패·척후·마법. 직업을 모르는 옛 유닛은 기준값(50)이다.
pub const JOB_TIMIDITY_SWORD: u32 = 30;
pub const JOB_TIMIDITY_SHIELD: u32 = 20;
pub const JOB_TIMIDITY_SCOUT: u32 = 50;
pub const JOB_TIMIDITY_MAGIC: u32 = 60;
/// 직업을 모르는 용병·병사의 겁 (도주 확률 곱이 1).
pub const JOB_TIMIDITY_DEFAULT: u32 = 50;
