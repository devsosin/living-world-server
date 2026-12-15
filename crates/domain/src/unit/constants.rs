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
