//! 부대 고정 값.

/// 지휘 슬롯 상한 (DOC-2: 8 로 고정, 용병·사병·포획 몬스터 모두 1칸).
pub const ARMY_SLOT_LIMIT: usize = 8;

/// 포획 직후·옛 저장본의 유대감.
pub const DEFAULT_BOND: u32 = 20;

/// 보류 목록 상한 (SRV-20): 넘으면 가장 오래된 개체부터 자동 방생한다.
pub const PENDING_LIMIT: usize = 3;
