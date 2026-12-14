//! 흔적 조사 고정 값 (design/22·21, 수치는 가설).

/// 조사하려면 흔적 지점에서 이 거리(km) 안이어야 한다 (`approach_nearby` 로 다가간다).
pub const INVESTIGATE_RANGE_KM: f64 = 0.5;

/// 조사 한 번이 쓰는 게임 시간 (분).
pub const INVESTIGATE_MINUTES: u64 = 20;

/// 같은 체인의 조사 사이 최소 간격 (게임 분, 조사를 시작한 시각 기준).
pub const INVESTIGATE_GAP_MINUTES: u64 = 30;

/// 장소가 드러나는 데 필요한 단서 수: 기본, 추적 숙련이 충분할 때.
pub const CLUES_NEEDED: u32 = 3;
pub const CLUES_NEEDED_TRACKING: u32 = 2;

/// 이 숙련 이상이면 필요 단서가 줄어든다 (`tracking`).
pub const TRACKING_MASTERY_FEWER_CLUES: u32 = 3;

/// 정찰 숙련 한 단계가 반경에 더하는 비율과 상한 (`1 + 0.1 × 숙련`, 최대 1.5).
pub const SCOUTING_RADIUS_PER_LEVEL: f64 = 0.1;
pub const SCOUTING_RADIUS_MAX_FACTOR: f64 = 1.5;

/// 방위 힌트의 거리 반올림 단위(km): 추적 미발견 2, 숙련마다 0.25 씩 줄고 하한 0.5.
pub const HINT_STEP_KM: f64 = 2.0;
pub const HINT_STEP_PER_LEVEL_KM: f64 = 0.25;
pub const HINT_STEP_MIN_KM: f64 = 0.5;
