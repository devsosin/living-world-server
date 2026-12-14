//! 가방 고정 값 (밸런스 가설, design/20).

/// 기본 가방 칸 수 (D-026 A).
pub const DEFAULT_BAG_CAPACITY: u32 = 24;

/// 소모품 한 칸의 묶음 상한.
pub const CONSUMABLE_STACK_CAP: u32 = 20;

/// 재료 한 칸의 묶음 상한.
pub const MATERIAL_STACK_CAP: u32 = 50;

/// 장비는 개체당 한 칸.
pub const EQUIPMENT_STACK_CAP: u32 = 1;
