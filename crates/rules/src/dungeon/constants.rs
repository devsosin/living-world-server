//! 던전 고정 값 (design/22, 수치는 가설).

/// 함정 해제 성공률 `clamp(0.5 + 정찰 숙련 × 0.08 + 회피 보정, 0.1, 0.95)`.
pub const TRAP_BASE_CHANCE: f64 = 0.5;
pub const TRAP_CHANCE_PER_MASTERY: f64 = 0.08;
/// 회피 1 당 해제 성공률 보정 (회피 6 이면 +3%p).
pub const TRAP_CHANCE_PER_EVASION: f64 = 0.005;
pub const TRAP_CHANCE_MIN: f64 = 0.1;
pub const TRAP_CHANCE_MAX: f64 = 0.95;

/// 해제 실패 피해: 최대 HP 의 이 퍼센트 (HP 1 밑으로는 내려가지 않는다).
pub const TRAP_DAMAGE_PERCENT: u32 = 15;

/// 휴식 방이 회복하는 HP·MP 비율 (최대치의 퍼센트).
pub const REST_ROOM_PERCENT: u32 = 50;

/// 이 정찰 숙련부터 다음 방의 종류가 보인다.
pub const SCOUTING_PREVIEW_MASTERY: u32 = 5;

/// 입구 위치로 보는 거리(km): 발견한 숨은 장소에서 이 안에 서 있으면 입장할 수 있다.
pub const ENTRANCE_RANGE_KM: f64 = 0.5;

/// 던전 전투 방에서 도주·무승부로 빠져나온 뒤 같은 방에 다시 맞설 수 없는 안전 시간 (게임 분, D-101).
/// 길이는 결정 대기 중이라 잠정값이다 (선택지 10 / 30 / 60분).
pub const FLEE_SAFE_MINUTES: u64 = 30;
