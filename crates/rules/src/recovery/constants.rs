//! 회복 고정 값 (D-020 A, 모두 계측 후 조정하는 가설). 단위: 최대치의 게임 분당 ‰.

/// 야외 휴식: 게임 분당 2.5% (낮은 HP 10% → 50% 가 게임 16분, 6배속 실제 약 2.7분).
pub const FIELD_REST_PERMILLE: u32 = 25;

/// 거점(마을·성문) 휴식: 게임 분당 5% (10% → 전부 게임 18분, 6배속 실제 3분).
pub const SETTLEMENT_REST_PERMILLE: u32 = 50;

/// 이동·대기 중 자연 회복: 게임 분당 0.2% (게임 1시간에 12%).
pub const NATURAL_PERMILLE: u32 = 2;
